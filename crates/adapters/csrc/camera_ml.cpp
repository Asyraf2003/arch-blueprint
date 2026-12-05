#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <dlfcn.h>
#include <fstream>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

#include <opencv2/core.hpp>
#include <opencv2/core/ocl.hpp>
#include <opencv2/dnn.hpp>
#include <opencv2/geometry/2d.hpp>
#include <opencv2/imgcodecs.hpp>
#include <opencv2/imgproc.hpp>
#include <opencv2/objdetect/face.hpp>
#include <opencv2/ximgproc/edge_filter.hpp>

#if __has_include(<onnxruntime_c_api.h>)
#include <onnxruntime_c_api.h>
#define BP_HAS_ORT_HEADER 1
#else
#define BP_HAS_ORT_HEADER 0
#endif

namespace {

constexpr int kLeftEye[16] = {33, 7, 163, 144, 145, 153, 154, 155,
                              133, 173, 157, 158, 159, 160, 161, 246};
constexpr int kRightEye[16] = {362, 382, 381, 380, 374, 373, 390, 249,
                               263, 466, 388, 387, 386, 385, 384, 398};
constexpr int kLeftIris[5] = {468, 469, 470, 471, 472};
constexpr int kRightIris[5] = {473, 474, 475, 476, 477};
constexpr int kNoseTip = 1;

void write_err(char* buf, size_t len, const std::string& msg) {
    if (!buf || len == 0) return;
    size_t n = std::min(len - 1, msg.size());
    std::memcpy(buf, msg.data(), n);
    buf[n] = '\0';
}

// --- MediaPipe C API ABI definitions (exact match to mediapipe 1.1.1 tasks/c/libmediapipe.so) ---

struct MpBaseOptionsC {
    const char* model_asset_buffer;
    unsigned int model_asset_buffer_count;
    const char* model_asset_path;
    int file_descriptor;
    int delegate;
    int host_environment;
    int host_system;
    const char* host_version;
    const char* ca_bundle_path;
    const char* app_id;
    const char* app_version;
};

struct MpNormalizedLandmarkC {
    float x;
    float y;
    float z;
    bool has_visibility;
    float visibility;
    bool has_presence;
    float presence;
    const char* name;
};

struct MpNormalizedLandmarksC {
    const MpNormalizedLandmarkC* landmarks;
    uint32_t landmarks_count;
};

struct MpFaceLandmarkerResultC {
    const MpNormalizedLandmarksC* face_landmarks;
    uint32_t face_landmarks_count;
    const void* face_blendshapes;
    uint32_t face_blendshapes_count;
    const void* facial_transformation_matrixes;
    uint32_t facial_transformation_matrixes_count;
};

using MpFaceLandmarkerCallback = void (*)(int32_t, const MpFaceLandmarkerResultC*, void*, int64_t);

struct MpFaceLandmarkerOptionsC {
    MpBaseOptionsC base_options;
    int running_mode;
    int num_faces;
    float min_face_detection_confidence;
    float min_face_presence_confidence;
    float min_tracking_confidence;
    bool output_face_blendshapes;
    bool output_facial_transformation_matrixes;
    MpFaceLandmarkerCallback result_callback;
};

using FnMpImageCreateFromUint8Data = int (*)(int, int, int, const uint8_t*, int, void**, char**);
using FnMpImageFree = void (*)(void*);
using FnMpFaceLandmarkerCreate = int (*)(const MpFaceLandmarkerOptionsC*, void**, char**);
using FnMpFaceLandmarkerDetectForVideo =
    int (*)(void*, void*, const void*, int64_t, MpFaceLandmarkerResultC*, char**);
using FnMpFaceLandmarkerCloseResult = void (*)(MpFaceLandmarkerResultC*);
using FnMpFaceLandmarkerClose = int (*)(void*, char**);

struct EyeGeometry {
    std::vector<cv::Point2f> eye_points;
    cv::Point2f eye_center;
    cv::Point2f iris_center;
    float iris_radius;
    cv::Point2f normalized_offset;
    float width;
    float height;
    int x1, y1, x2, y2;
    float correction_weight;
};

float smooth_falloff(float value, float start, float end) {
    if (value <= start) return 1.0f;
    if (value >= end) return 0.0f;
    float p = (value - start) / (end - start);
    float s = p * p * (3.0f - 2.0f * p);
    return 1.0f - s;
}

float smoothstep_f(float edge0, float edge1, float x) {
    if (std::fabs(edge1 - edge0) < 1e-6f) return (x >= edge1) ? 1.0f : 0.0f;
    float t = std::clamp((x - edge0) / (edge1 - edge0), 0.0f, 1.0f);
    return t * t * (3.0f - 2.0f * t);
}

cv::Vec3f sample_bilinear_f32(const cv::Mat& img, float x, float y) {
    x = std::clamp(x, 0.0f, static_cast<float>(img.cols - 1));
    y = std::clamp(y, 0.0f, static_cast<float>(img.rows - 1));
    int x0 = static_cast<int>(std::floor(x));
    int y0 = static_cast<int>(std::floor(y));
    int x1 = std::min(x0 + 1, img.cols - 1);
    int y1 = std::min(y0 + 1, img.rows - 1);
    float fx = x - static_cast<float>(x0);
    float fy = y - static_cast<float>(y0);
    const cv::Vec3f& p00 = img.at<cv::Vec3f>(y0, x0);
    const cv::Vec3f& p10 = img.at<cv::Vec3f>(y0, x1);
    const cv::Vec3f& p01 = img.at<cv::Vec3f>(y1, x0);
    const cv::Vec3f& p11 = img.at<cv::Vec3f>(y1, x1);
    cv::Vec3f top = p00 * (1.0f - fx) + p10 * fx;
    cv::Vec3f bot = p01 * (1.0f - fx) + p11 * fx;
    return top * (1.0f - fy) + bot * fy;
}

float sample_mask_bilinear(const cv::Mat& mask, float x, float y) {
    x = std::clamp(x, 0.0f, static_cast<float>(mask.cols - 1));
    y = std::clamp(y, 0.0f, static_cast<float>(mask.rows - 1));
    int x0 = static_cast<int>(std::floor(x));
    int y0 = static_cast<int>(std::floor(y));
    int x1 = std::min(x0 + 1, mask.cols - 1);
    int y1 = std::min(y0 + 1, mask.rows - 1);
    float fx = x - static_cast<float>(x0);
    float fy = y - static_cast<float>(y0);
    float m00 = mask.at<float>(y0, x0);
    float m10 = mask.at<float>(y0, x1);
    float m01 = mask.at<float>(y1, x0);
    float m11 = mask.at<float>(y1, x1);
    return (m00 * (1.0f - fx) + m10 * fx) * (1.0f - fy) +
           (m01 * (1.0f - fx) + m11 * fx) * fy;
}

bool measure_eye(const MpNormalizedLandmarkC* lm,
                 const int* eye_idx,
                 const int* iris_idx,
                 int img_w,
                 int img_h,
                 EyeGeometry& out) {
    out.eye_points.resize(16);
    float min_x = 1e9f, max_x = -1e9f, min_y = 1e9f, max_y = -1e9f;
    std::vector<cv::Point> rounded(16);
    for (int i = 0; i < 16; ++i) {
        float x = lm[eye_idx[i]].x * static_cast<float>(img_w);
        float y = lm[eye_idx[i]].y * static_cast<float>(img_h);
        if (!std::isfinite(x) || !std::isfinite(y)) return false;
        out.eye_points[i] = cv::Point2f(x, y);
        rounded[i] = cv::Point(static_cast<int>(std::lrint(x)), static_cast<int>(std::lrint(y)));
        min_x = std::min(min_x, x);
        max_x = std::max(max_x, x);
        min_y = std::min(min_y, y);
        max_y = std::max(max_y, y);
    }

    // Landmark iris_idx[0] is the MediaPipe iris center; [1..4] are its 4 cardinal rim points.
    float iris_x = lm[iris_idx[0]].x * static_cast<float>(img_w);
    float iris_y = lm[iris_idx[0]].y * static_cast<float>(img_h);
    if (!std::isfinite(iris_x) || !std::isfinite(iris_y)) return false;

    float r_sum = 0.0f;
    for (int i = 1; i < 5; ++i) {
        float rx = lm[iris_idx[i]].x * static_cast<float>(img_w);
        float ry = lm[iris_idx[i]].y * static_cast<float>(img_h);
        if (!std::isfinite(rx) || !std::isfinite(ry)) return false;
        r_sum += std::hypot(rx - iris_x, ry - iris_y);
    }

    float eye_w = max_x - min_x;
    float eye_h = max_y - min_y;
    if (eye_w < 10.0f || eye_h < 2.5f) return false;
    float openness = eye_h / std::max(eye_w, 1.0f);
    if (openness < 0.12f) return false;

    float iris_r = std::clamp(r_sum * 0.25f, eye_w * 0.14f, eye_w * 0.27f);

    cv::Rect rect = cv::boundingRect(rounded);
    int pad = std::max({static_cast<int>(std::lround(eye_w * 0.18f)),
                        static_cast<int>(std::lround(eye_h * 0.75f)), 5});
    int x1 = std::max(0, rect.x - pad);
    int y1 = std::max(0, rect.y - pad);
    int x2 = std::min(img_w, rect.x + rect.width + pad);
    int y2 = std::min(img_h, rect.y + rect.height + pad);
    if (x2 - x1 < 12 || y2 - y1 < 8) return false;

    cv::Point2f center((min_x + max_x) * 0.5f, (min_y + max_y) * 0.5f);
    cv::Point2f offset((iris_x - center.x) / eye_w, (iris_y - center.y) / eye_h);

    // Smoothly disable on blinks/closed lids, while keeping full strength across
    // normal screen-reading downward gaze (offset.y > 0 up to 0.58) and moderate left/right gaze.
    float blink_w = smoothstep_f(0.13f, 0.20f, openness);
    float horiz_w = smooth_falloff(std::fabs(offset.x), 0.36f, 0.58f);
    float vert_w = (offset.y >= 0.0f)
                       ? smooth_falloff(offset.y, 0.58f, 0.88f)
                       : smooth_falloff(-offset.y, 0.38f, 0.62f);

    out.eye_center = center;
    out.iris_center = cv::Point2f(iris_x, iris_y);
    out.iris_radius = iris_r;
    out.normalized_offset = offset;
    out.width = eye_w;
    out.height = eye_h;
    out.x1 = x1;
    out.y1 = y1;
    out.x2 = x2;
    out.y2 = y2;
    out.correction_weight = blink_w * std::min(horiz_w, vert_w);
    return true;
}

// Iris-relocation gaze redirection: keeps upper/lower eyelids & eyelashes completely
// stationary, reconstructs shaded sclera behind the old iris, and composites the real
// iris + pupil + catchlight at the camera-directed position clipped behind the lids.
void redirect_eye_iris(cv::Mat& frame, const EyeGeometry& eye, float shift_x, float shift_y) {
    if (std::fabs(shift_x) < 0.35f && std::fabs(shift_y) < 0.35f) return;
    cv::Rect roi_rect(eye.x1, eye.y1, eye.x2 - eye.x1, eye.y2 - eye.y1);
    int rw = roi_rect.width;
    int rh = roi_rect.height;
    cv::Mat roi_f;
    frame(roi_rect).convertTo(roi_f, CV_32FC3);

    // Build soft inner eyelid opening mask so lashes and surrounding skin stay untouched.
    cv::Mat poly_u8 = cv::Mat::zeros(rh, rw, CV_8UC1);
    std::vector<cv::Point> local_pts(16);
    float min_ly = static_cast<float>(rh), max_ly = 0.0f;
    for (int i = 0; i < 16; ++i) {
        float lx = eye.eye_points[i].x - static_cast<float>(eye.x1);
        float ly = eye.eye_points[i].y - static_cast<float>(eye.y1);
        min_ly = std::min(min_ly, ly);
        max_ly = std::max(max_ly, ly);
        local_pts[i] = cv::Point(static_cast<int>(std::lrint(lx)), static_cast<int>(std::lrint(ly)));
    }
    std::vector<cv::Point> hull;
    cv::convexHull(local_pts, hull);
    cv::fillConvexPoly(poly_u8, hull, cv::Scalar(255));
    if (eye.height >= 12.0f) {
        cv::Mat k3 = cv::getStructuringElement(cv::MORPH_ELLIPSE, cv::Size(3, 3));
        cv::erode(poly_u8, poly_u8, k3);
    }
    cv::Mat inner_mask;
    poly_u8.convertTo(inner_mask, CV_32FC1, 1.0 / 255.0);
    double mask_sigma = std::clamp(static_cast<double>(eye.height) * 0.12, 0.65, 1.6);
    cv::GaussianBlur(inner_mask, inner_mask, cv::Size(0, 0), mask_sigma, mask_sigma);
    cv::min(inner_mask, 1.0f, inner_mask);
    cv::max(inner_mask, 0.0f, inner_mask);

    float ix = eye.iris_center.x - static_cast<float>(eye.x1);
    float iy = eye.iris_center.y - static_cast<float>(eye.y1);
    float r = eye.iris_radius;
    float lid_span = std::max(4.0f, max_ly - min_ly);

    // Sample visible sclera color (inside eye opening, outside old iris disc) + its average shade.
    cv::Vec3d sclera_sum(0.0, 0.0, 0.0);
    double sclera_w_sum = 0.0;
    double shade_w_sum = 0.0;
    for (int y = 0; y < rh; ++y) {
        const float* mrow = inner_mask.ptr<float>(y);
        const cv::Vec3f* prow = roi_f.ptr<cv::Vec3f>(y);
        float v_pos = std::clamp((static_cast<float>(y) - min_ly) / lid_span, 0.0f, 1.0f);
        float shade = 0.78f + 0.26f * smoothstep_f(0.0f, 0.55f, v_pos);
        for (int x = 0; x < rw; ++x) {
            float m = mrow[x];
            if (m < 0.55f) continue;
            float d = std::hypot(static_cast<float>(x) - ix, static_cast<float>(y) - iy);
            if (d <= r * 1.15f) continue;
            // Favor genuine sclera over dark lash-corner pixels using luminance weight.
            const cv::Vec3f& px = prow[x];
            double lum = 0.114 * px[0] + 0.587 * px[1] + 0.299 * px[2];
            double w = static_cast<double>(m) * (0.25 + lum / 255.0);
            sclera_sum += cv::Vec3d(px[0], px[1], px[2]) * w;
            sclera_w_sum += w;
            shade_w_sum += static_cast<double>(shade) * w;
        }
    }
    if (sclera_w_sum < 1.0) {
        // Fallback if iris fills almost the whole aperture: use brighter interior eye pixels.
        for (int y = 0; y < rh; ++y) {
            const float* mrow = inner_mask.ptr<float>(y);
            const cv::Vec3f* prow = roi_f.ptr<cv::Vec3f>(y);
            for (int x = 0; x < rw; ++x) {
                float m = mrow[x];
                if (m < 0.5f) continue;
                const cv::Vec3f& px = prow[x];
                double lum = 0.114 * px[0] + 0.587 * px[1] + 0.299 * px[2];
                double w = static_cast<double>(m) * (lum / 255.0) * (lum / 255.0);
                sclera_sum += cv::Vec3d(px[0], px[1], px[2]) * w;
                sclera_w_sum += w;
                shade_w_sum += w;
            }
        }
    }
    if (sclera_w_sum < 1e-3) return;
    cv::Vec3f sclera_base(static_cast<float>(sclera_sum[0] / sclera_w_sum),
                          static_cast<float>(sclera_sum[1] / sclera_w_sum),
                          static_cast<float>(sclera_sum[2] / sclera_w_sum));
    float mean_shade = std::max(0.5f, static_cast<float>(shade_w_sum / sclera_w_sum));

    // Step A: Erase old iris into naturally shaded sclera (strictly inside inner_mask).
    cv::Mat clean_eye = roi_f.clone();
    float erase_outer = r * 1.24f;
    float erase_inner = r * 0.82f;
    for (int y = 0; y < rh; ++y) {
        const float* mrow = inner_mask.ptr<float>(y);
        cv::Vec3f* crow = clean_eye.ptr<cv::Vec3f>(y);
        float v_pos = std::clamp((static_cast<float>(y) - min_ly) / lid_span, 0.0f, 1.0f);
        float shade_ratio = (0.78f + 0.26f * smoothstep_f(0.0f, 0.55f, v_pos)) / mean_shade;
        cv::Vec3f row_sclera(std::clamp(sclera_base[0] * shade_ratio, 0.0f, 255.0f),
                             std::clamp(sclera_base[1] * shade_ratio, 0.0f, 255.0f),
                             std::clamp(sclera_base[2] * shade_ratio, 0.0f, 255.0f));
        for (int x = 0; x < rw; ++x) {
            float m = mrow[x];
            if (m <= 0.01f) continue;
            float d_old = std::hypot(static_cast<float>(x) - ix, static_cast<float>(y) - iy);
            if (d_old >= erase_outer) continue;
            float old_w = smoothstep_f(erase_outer, erase_inner, d_old) * m;
            crow[x] = crow[x] * (1.0f - old_w) + row_sclera * old_w;
        }
    }

    // Step B: Composite the real iris + pupil + specular catchlight at (nx, ny),
    // clipped strictly by stationary inner_mask so eyelids naturally overlap the iris.
    float nx = ix + shift_x;
    float ny = iy + shift_y;
    float paste_outer = r * 1.14f;
    float paste_inner = r * 0.78f;
    cv::Mat out_f = clean_eye.clone();
    for (int y = 0; y < rh; ++y) {
        const float* mrow = inner_mask.ptr<float>(y);
        const cv::Vec3f* crow = clean_eye.ptr<cv::Vec3f>(y);
        cv::Vec3f* orow = out_f.ptr<cv::Vec3f>(y);
        float v_pos = std::clamp((static_cast<float>(y) - min_ly) / lid_span, 0.0f, 1.0f);
        // Subtle upper-eyelid cast shadow over the top rim of the relocated iris.
        float lid_shadow = 0.84f + 0.16f * smoothstep_f(0.0f, 0.35f, v_pos);
        for (int x = 0; x < rw; ++x) {
            float m = mrow[x];
            if (m <= 0.01f) continue;
            float dx = static_cast<float>(x) - nx;
            float dy = static_cast<float>(y) - ny;
            float d_new = std::hypot(dx, dy);
            if (d_new >= paste_outer) continue;

            float sx = ix + dx;
            float sy = iy + dy;
            // If source rim pixel was occluded behind an eyelid in the raw frame,
            // mirror vertically inside the iris so lower/upper lash skin never gets stamped.
            if (sample_mask_bilinear(inner_mask, sx, sy) < 0.45f) {
                float alt_y = iy - dy * 0.75f;
                if (sample_mask_bilinear(inner_mask, sx, alt_y) >= 0.45f) {
                    sy = alt_y;
                } else {
                    sx = ix + dx * 0.65f;
                    sy = iy + dy * 0.45f;
                }
            }
            cv::Vec3f iris_px = sample_bilinear_f32(roi_f, sx, sy) * lid_shadow;
            float iris_a = smoothstep_f(paste_outer, paste_inner, d_new) * m;
            orow[x] = crow[x] * (1.0f - iris_a) + iris_px * iris_a;
        }
    }

    cv::Mat out_u8;
    out_f.convertTo(out_u8, CV_8UC3);
    out_u8.copyTo(frame(roi_rect));
}

// Precompute an anti-aliased circular lens-aperture bokeh kernel with subtle
// outer-ring spherical energy (mimicking f/1.4-f/2.0 optical bokeh).
cv::Mat make_bokeh_disk_kernel(int radius) {
    int size = radius * 2 + 1;
    cv::Mat kernel(size, size, CV_32FC1, cv::Scalar(0.0f));
    float r_f = static_cast<float>(radius);
    double sum = 0.0;
    for (int y = -radius; y <= radius; ++y) {
        float* row = kernel.ptr<float>(y + radius);
        for (int x = -radius; x <= radius; ++x) {
            float d = std::hypot(static_cast<float>(x), static_cast<float>(y));
            float cov = std::clamp(r_f + 0.5f - d, 0.0f, 1.0f);
            if (cov > 0.0f) {
                float norm_r = std::min(1.0f, d / std::max(1.0f, r_f));
                float ring = 1.0f + 0.16f * norm_r * norm_r;
                float val = cov * ring;
                row[x + radius] = val;
                sum += static_cast<double>(val);
            }
        }
    }
    if (sum > 0.0) {
        kernel /= static_cast<float>(sum);
    }
    return kernel;
}

// Render balanced 6/10 DSLR-like optical disc bokeh with strict foreground
// exclusion (`alpha > 0.15 -> weight 0`) so subject skin/clothing NEVER bleeds
// into the background blur halo, while background fills cleanly behind edges.
void render_optical_bokeh(const cv::Mat& small_bgr_f32,
                          const cv::Mat& alpha_small,
                          const cv::Mat& disk_kernel,
                          cv::Size out_size,
                          cv::Mat& out_bg_u8) {
    // Strictly exclude foreground + partial edge pixels from the background blur
    // source so neither skin/shirt spill nor glowing aura can form around the silhouette.
    cv::Mat bg_w = (0.15f - alpha_small) * (1.0f / 0.15f);
    cv::max(bg_w, 0.0f, bg_w);
    cv::min(bg_w, 1.0f, bg_w);
    bg_w = bg_w.mul(bg_w);

    // Gentle highlight-preserving bokeh (40% linear x^2 + 60% sRGB) for creamy
    // natural lens blur at balanced 6/10 strength.
    cv::Mat norm = small_bgr_f32 * (1.0f / 255.0f);
    cv::Mat lin;
    cv::multiply(norm, norm, lin);
    cv::Mat lifted = 0.4f * lin + 0.6f * norm;

    std::vector<cv::Mat> chans;
    cv::split(lifted, chans);
    for (auto& c : chans) {
        c = c.mul(bg_w);
    }
    cv::Mat weighted;
    cv::merge(chans, weighted);

    cv::Mat conv_color, conv_w;
    cv::filter2D(weighted, conv_color, CV_32F, disk_kernel, cv::Point(-1, -1), 0.0,
                 cv::BORDER_REPLICATE);
    cv::filter2D(bg_w, conv_w, CV_32F, disk_kernel, cv::Point(-1, -1), 0.0,
                 cv::BORDER_REPLICATE);

    // Where a pixel lies deep inside the foreground (conv_w ~ 0), blend gracefully
    // to a plain blurred pixel so division never explodes or amplifies noise.
    cv::Mat fallback_color;
    cv::GaussianBlur(lifted, fallback_color, cv::Size(0, 0), 4.0);
    cv::Mat valid = conv_w * 20.0f;
    cv::min(valid, 1.0f, valid);
    cv::max(valid, 0.0f, valid);
    cv::Mat safe_w;
    cv::max(conv_w, 1e-4f, safe_w);

    std::vector<cv::Mat> fb_chans;
    cv::split(conv_color, chans);
    cv::split(fallback_color, fb_chans);
    for (size_t i = 0; i < chans.size(); ++i) {
        cv::Mat c = (chans[i] / safe_w).mul(valid) + fb_chans[i].mul(1.0f - valid);
        cv::max(c, 0.0f, c);
        cv::min(c, 1.0f, c);
        // Invert 0.4*x^2 + 0.6*x = y  =>  x = (-0.6 + sqrt(0.36 + 1.6*y)) / 0.8
        cv::Mat disc = 0.36f + 1.6f * c;
        cv::sqrt(disc, disc);
        chans[i] = (disc - 0.6f) * (255.0f / 0.8f);
        cv::max(chans[i], 0.0f, chans[i]);
        cv::min(chans[i], 255.0f, chans[i]);
    }
    cv::Mat bg_f, bg_small_u8;
    cv::merge(chans, bg_f);
    bg_f.convertTo(bg_small_u8, CV_8UC3);
    cv::resize(bg_small_u8, out_bg_u8, out_size, 0, 0, cv::INTER_LINEAR);
}

bool ends_with(const std::string& s, const char* suffix) {
    size_t slen = std::strlen(suffix);
    return s.size() >= slen && s.compare(s.size() - slen, slen, suffix) == 0;
}

#if BP_HAS_ORT_HEADER
bool ort_ok(const OrtApi* api, OrtStatus* st, std::string& err_out) {
    if (!st) return true;
    const char* msg = api->GetErrorMessage(st);
    err_out = msg ? msg : "ONNX Runtime error";
    api->ReleaseStatus(st);
    return false;
}
#endif

}  // namespace

struct BpCamBlur {
    bool use_rvm = false;
    cv::dnn::Net net;
    cv::Mat bokeh_kernel;
    int last_w = 0;
    int last_h = 0;

#if BP_HAS_ORT_HEADER
    const OrtApi* ort = nullptr;
    OrtEnv* env = nullptr;
    OrtSessionOptions* opts = nullptr;
    OrtSession* session = nullptr;
    OrtMemoryInfo* mem_info = nullptr;
    std::array<std::vector<float>, 4> rec_data;
    std::array<std::vector<int64_t>, 4> rec_shape;
    std::vector<float> src_buf;

    void reset_rvm_state() {
        for (int i = 0; i < 4; ++i) {
            rec_data[i].assign(1, 0.0f);
            rec_shape[i] = {1, 1, 1, 1};
        }
    }
#endif

    ~BpCamBlur() {
#if BP_HAS_ORT_HEADER
        if (ort) {
            if (mem_info) ort->ReleaseMemoryInfo(mem_info);
            if (session) ort->ReleaseSession(session);
            if (opts) ort->ReleaseSessionOptions(opts);
            if (env) ort->ReleaseEnv(env);
        }
#endif
    }
};

struct BpCamFraming {
    cv::Ptr<cv::FaceDetectorYN> detector;
    cv::Mat canvas;
    std::array<double, 3> view = {0.5, 0.5, 1.0};          // active crop {cx, cy, size}
    std::array<double, 3> vel = {0.0, 0.0, 0.0};           // critically-damped glide velocity
    std::array<double, 3> anchor = {0.5, 0.5, 1.0};        // settled target {cx, cy, size}
    std::array<double, 4> smooth_face = {0.5, 0.45, 0.2, 0.25}; // EMA-filtered {cx, cy, w, h}
    bool has_face = false;
    bool initialized = false;
    bool gliding = false;
    double drift_dwell = 0.0;
    double zoom_dwell = 0.0;
    double last_seen = -1.0;
    double last_update = -1.0;
};

struct BpCamEye {
    void* dl_handle = nullptr;
    void* mp_handle = nullptr;
    FnMpImageCreateFromUint8Data img_create = nullptr;
    FnMpImageFree img_free = nullptr;
    FnMpFaceLandmarkerDetectForVideo detect_video = nullptr;
    FnMpFaceLandmarkerCloseResult close_result = nullptr;
    FnMpFaceLandmarkerClose close_lm = nullptr;
    int64_t stamp_ms = 0;
    bool has_smooth = false;
    cv::Point2f smoothed_correction{0.0f, 0.0f};
    bool has_prev_disp = false;
    cv::Point2f prev_disparity{0.0f, 0.0f};

    void reset() {
        has_smooth = false;
        has_prev_disp = false;
    }

    ~BpCamEye() {
        if (mp_handle && close_lm) {
            char* err = nullptr;
            close_lm(mp_handle, &err);
            mp_handle = nullptr;
        }
        // Intentionally do not dlclose libmediapipe.so: its XNNPACK/Abseil
        // process-wide statics are not unload-safe.
        dl_handle = nullptr;
    }
};

extern "C" {

int bp_cam_bgr_to_i420(const uint8_t* bgr, int width, int height, uint8_t* out_yuv) {
    if (!bgr || !out_yuv || width <= 0 || height <= 0) return -1;
    try {
        cv::Mat src(height, width, CV_8UC3, const_cast<uint8_t*>(bgr));
        cv::Mat dst(height + height / 2, width, CV_8UC1, out_yuv);
        cv::cvtColor(src, dst, cv::COLOR_BGR2YUV_I420);
        return 0;
    } catch (...) {
        return -1;
    }
}

BpCamBlur* bp_cam_blur_create(const char* model_path, char* err_buf, size_t err_len) {
    if (!model_path) {
        write_err(err_buf, err_len, "model_path null");
        return nullptr;
    }
    try {
        cv::setNumThreads(4);
        cv::ocl::setUseOpenCL(false);
        auto ctx = std::make_unique<BpCamBlur>();
        // Radius 6 on 480x270 (~24px effective at 1080p): balanced 6/10 portrait bokeh,
        // ~6x faster than r=11 on 640x360 so FPS stays smooth without motion ghosting.
        ctx->bokeh_kernel = make_bokeh_disk_kernel(6);
        std::string path_str(model_path);

#if BP_HAS_ORT_HEADER
        if (ends_with(path_str, ".onnx")) {
            const char* ort_libs[] = {
                "/usr/lib/libonnxruntime.so.1",
                "/usr/lib/libonnxruntime.so",
                "libonnxruntime.so.1",
                "libonnxruntime.so",
            };
            void* dl = nullptr;
            for (const char* libp : ort_libs) {
                dl = dlopen(libp, RTLD_NOW | RTLD_LOCAL | RTLD_NODELETE);
                if (dl) break;
            }
            if (!dl) {
                write_err(err_buf, err_len, "libonnxruntime.so.1 tidak ditemukan untuk RVM bokeh.");
                return nullptr;
            }
            using FnGetApiBase = const OrtApiBase* (*)();
            auto get_base = reinterpret_cast<FnGetApiBase>(dlsym(dl, "OrtGetApiBase"));
            if (!get_base || !get_base()) {
                write_err(err_buf, err_len, "OrtGetApiBase tidak tersedia di libonnxruntime.");
                return nullptr;
            }
            ctx->ort = get_base()->GetApi(ORT_API_VERSION);
            if (!ctx->ort) {
                write_err(err_buf, err_len, "Versi OrtApi tidak cocok.");
                return nullptr;
            }
            std::string oerr;
            if (!ort_ok(ctx->ort,
                        ctx->ort->CreateEnv(ORT_LOGGING_LEVEL_ERROR, "bp_rvm", &ctx->env), oerr) ||
                !ort_ok(ctx->ort, ctx->ort->CreateSessionOptions(&ctx->opts), oerr) ||
                !ort_ok(ctx->ort, ctx->ort->SetIntraOpNumThreads(ctx->opts, 4), oerr) ||
                !ort_ok(ctx->ort, ctx->ort->SetInterOpNumThreads(ctx->opts, 1), oerr) ||
                !ort_ok(ctx->ort,
                        ctx->ort->SetSessionGraphOptimizationLevel(ctx->opts, ORT_ENABLE_ALL),
                        oerr) ||
                !ort_ok(ctx->ort,
                        ctx->ort->CreateSession(ctx->env, model_path, ctx->opts, &ctx->session),
                        oerr) ||
                !ort_ok(ctx->ort,
                        ctx->ort->CreateCpuMemoryInfo(OrtArenaAllocator, OrtMemTypeDefault,
                                                      &ctx->mem_info),
                        oerr)) {
                write_err(err_buf, err_len, "ONNX Runtime RVM gagal: " + oerr);
                return nullptr;
            }
            ctx->use_rvm = true;
            ctx->reset_rvm_state();
            return ctx.release();
        }
#endif

#if CV_VERSION_MAJOR >= 5
        ctx->net = cv::dnn::readNetFromTFLite(cv::String(model_path), cv::dnn::ENGINE_OPENCV);
#else
        ctx->net = cv::dnn::readNetFromTFLite(cv::String(model_path));
        ctx->net.setPreferableBackend(cv::dnn::DNN_BACKEND_OPENCV);
        ctx->net.setPreferableTarget(cv::dnn::DNN_TARGET_CPU);
#endif
        return ctx.release();
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("Model blur gagal dimuat: ") + e.what());
        return nullptr;
    }
}

void bp_cam_blur_destroy(BpCamBlur* ctx) {
    delete ctx;
}

int bp_cam_blur_process(BpCamBlur* ctx, uint8_t* bgr, int width, int height,
                        char* err_buf, size_t err_len) {
    if (!ctx || !bgr || width <= 0 || height <= 0) {
        write_err(err_buf, err_len, "argumen blur tidak valid");
        return -1;
    }
    try {
        cv::Mat frame(height, width, CV_8UC3, bgr);

#if BP_HAS_ORT_HEADER
        if (ctx->use_rvm && ctx->ort && ctx->session) {
            // Full-backbone 480x270 (downsample_ratio=1.0) maximizes hand/finger &
            // hair detail without outward dilation, then snaps strictly to real
            // silhouette edges via half-res guidedFilter (zero 1cm aura!).
            constexpr int kRvmW = 480;
            constexpr int kRvmH = 270;
            if (ctx->last_w != width || ctx->last_h != height) {
                ctx->reset_rvm_state();
                ctx->last_w = width;
                ctx->last_h = height;
            }

            cv::Mat small_u8, small_bgr_f32;
            cv::resize(frame, small_u8, cv::Size(kRvmW, kRvmH), 0, 0, cv::INTER_AREA);
            small_u8.convertTo(small_bgr_f32, CV_32FC3);

            const size_t plane = static_cast<size_t>(kRvmW) * static_cast<size_t>(kRvmH);
            ctx->src_buf.resize(plane * 3);
            float* dst_r = ctx->src_buf.data();
            float* dst_g = dst_r + plane;
            float* dst_b = dst_g + plane;
            const uint8_t* src_p = small_u8.data;
            constexpr float inv255 = 1.0f / 255.0f;
            for (size_t i = 0; i < plane; ++i) {
                dst_b[i] = static_cast<float>(src_p[i * 3 + 0]) * inv255;
                dst_g[i] = static_cast<float>(src_p[i * 3 + 1]) * inv255;
                dst_r[i] = static_cast<float>(src_p[i * 3 + 2]) * inv255;
            }

            std::array<int64_t, 4> src_shape = {1, 3, kRvmH, kRvmW};
            float ds_ratio = 0.75f;
            int64_t ds_shape = 1;
            const char* in_names[6] = {"src", "r1i", "r2i", "r3i", "r4i", "downsample_ratio"};
            const char* out_names[6] = {"fgr", "pha", "r1o", "r2o", "r3o", "r4o"};
            OrtValue* in_vals[6] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};
            OrtValue* out_vals[6] = {nullptr, nullptr, nullptr, nullptr, nullptr, nullptr};

            auto release_all = [&]() {
                for (int i = 0; i < 6; ++i) {
                    if (in_vals[i]) ctx->ort->ReleaseValue(in_vals[i]);
                    if (out_vals[i]) ctx->ort->ReleaseValue(out_vals[i]);
                }
            };

            std::string oerr;
            bool ok = ort_ok(
                ctx->ort,
                ctx->ort->CreateTensorWithDataAsOrtValue(
                    ctx->mem_info, ctx->src_buf.data(), ctx->src_buf.size() * sizeof(float),
                    src_shape.data(), src_shape.size(), ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                    &in_vals[0]),
                oerr);
            for (int i = 0; ok && i < 4; ++i) {
                ok = ort_ok(
                    ctx->ort,
                    ctx->ort->CreateTensorWithDataAsOrtValue(
                        ctx->mem_info, ctx->rec_data[i].data(),
                        ctx->rec_data[i].size() * sizeof(float), ctx->rec_shape[i].data(),
                        ctx->rec_shape[i].size(), ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                        &in_vals[i + 1]),
                    oerr);
            }
            if (ok) {
                ok = ort_ok(
                    ctx->ort,
                    ctx->ort->CreateTensorWithDataAsOrtValue(
                        ctx->mem_info, &ds_ratio, sizeof(float), &ds_shape, 1,
                        ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT, &in_vals[5]),
                    oerr);
            }
            if (ok) {
                ok = ort_ok(ctx->ort,
                            ctx->ort->Run(ctx->session, nullptr, in_names, in_vals, 6, out_names, 6,
                                          out_vals),
                            oerr);
            }
            if (!ok) {
                release_all();
                ctx->reset_rvm_state();
                write_err(err_buf, err_len, "RVM inferensi gagal: " + oerr);
                return -1;
            }

            // Copy persistent temporal states r1o..r4o for next frame.
            for (int i = 0; i < 4; ++i) {
                OrtTensorTypeAndShapeInfo* info = nullptr;
                if (!ort_ok(ctx->ort, ctx->ort->GetTensorTypeAndShape(out_vals[i + 2], &info),
                            oerr)) {
                    release_all();
                    ctx->reset_rvm_state();
                    write_err(err_buf, err_len, "RVM state shape gagal: " + oerr);
                    return -1;
                }
                size_t ndims = 0;
                size_t nelems = 0;
                ctx->ort->GetDimensionsCount(info, &ndims);
                ctx->ort->GetTensorShapeElementCount(info, &nelems);
                ctx->rec_shape[i].resize(ndims);
                ctx->ort->GetDimensions(info, ctx->rec_shape[i].data(), ndims);
                ctx->ort->ReleaseTensorTypeAndShapeInfo(info);

                float* rptr = nullptr;
                if (ort_ok(ctx->ort,
                           ctx->ort->GetTensorMutableData(out_vals[i + 2],
                                                          reinterpret_cast<void**>(&rptr)),
                           oerr) &&
                    rptr && nelems > 0) {
                    ctx->rec_data[i].assign(rptr, rptr + nelems);
                }
            }

            float* fgr_ptr = nullptr;
            float* pha_ptr = nullptr;
            if (!ort_ok(ctx->ort,
                        ctx->ort->GetTensorMutableData(out_vals[0],
                                                       reinterpret_cast<void**>(&fgr_ptr)),
                        oerr) ||
                !ort_ok(ctx->ort,
                        ctx->ort->GetTensorMutableData(out_vals[1],
                                                       reinterpret_cast<void**>(&pha_ptr)),
                        oerr) ||
                !fgr_ptr || !pha_ptr) {
                release_all();
                write_err(err_buf, err_len, "RVM output pointer gagal: " + oerr);
                return -1;
            }

            cv::Mat pha_small(kRvmH, kRvmW, CV_32FC1, pha_ptr);
            cv::Mat alpha_small;
            cv::min(pha_small, 1.0f, alpha_small);
            cv::max(alpha_small, 0.0f, alpha_small);
            if (!cv::checkRange(alpha_small, true)) {
                release_all();
                ctx->reset_rvm_state();
                write_err(err_buf, err_len, "RVM alpha tidak valid; tidak mengirim raw saat AI ON.");
                return -1;
            }
            alpha_small = alpha_small.clone();
            release_all();

            // Snap the matte strictly onto real physical edges (shoulders, arms,
            // hands = tight 2-4px transition; hair & moving edges = natural 5-15px
            // soft feathering) using fast single-channel guided filtering on 480x270
            // (~1.5ms vs ~35ms for half-res 3-channel) — ZERO outward dilation and
            // ZERO 1cm "aura" around the body!
            cv::Mat guide_small;
            cv::cvtColor(small_bgr_f32, guide_small, cv::COLOR_BGR2GRAY);
            guide_small *= (1.0f / 255.0f);
            cv::Mat alpha_guided;
            cv::ximgproc::guidedFilter(guide_small, alpha_small, alpha_guided, 4, 0.0002);
            cv::min(alpha_guided, 1.0f, alpha_guided);
            cv::max(alpha_guided, 0.0f, alpha_guided);

            // Symmetric S-curve anchored on the true 0.50 silhouette edge:
            //   pha >= 0.88 -> solid 1.0 (100% sharp interior)
            //   pha <= 0.12 -> solid 0.0 (100% blurred background, no halo outside body)
            //   0.12..0.88  -> smooth cubic S-curve feathering
            cv::Mat t = (alpha_guided - 0.12f) * (1.0f / 0.76f);
            cv::min(t, 1.0f, t);
            cv::max(t, 0.0f, t);
            cv::Mat smooth_alpha = t.mul(t).mul(3.0f - 2.0f * t);

            // Render balanced 6/10 optical disc bokeh background using strictly
            // foreground-excluded pixels (zero subject spill into bokeh).
            cv::Mat bg_full;
            render_optical_bokeh(small_bgr_f32, smooth_alpha, ctx->bokeh_kernel,
                                 cv::Size(width, height), bg_full);

            // Composite native 1080p frame directly over 6/10 optical bokeh.
            cv::Mat alpha_full;
            cv::resize(smooth_alpha, alpha_full, cv::Size(width, height), 0, 0, cv::INTER_LINEAR);
            cv::Mat inv_alpha = 1.0f - alpha_full;
            cv::Mat blended;
            cv::blendLinear(frame, bg_full, alpha_full, inv_alpha, blended);
            blended.copyTo(frame);
            return 0;
        }
#endif

        cv::Mat blob = cv::dnn::blobFromImage(frame, 1.0 / 255.0, cv::Size(256, 144),
                                              cv::Scalar(0, 0, 0), true, false);
        ctx->net.setInput(blob);
        cv::Mat output = ctx->net.forward();
        if (output.dims != 4 || output.size[0] != 1 || output.size[1] != 1 ||
            output.size[2] != 144 || output.size[3] != 256) {
            write_err(err_buf, err_len,
                      "output model tidak valid; tidak mengirim raw saat AI ON.");
            return -1;
        }
        cv::Mat prob(144, 256, CV_32FC1, output.ptr<float>());
        if (!cv::checkRange(prob, true)) {
            write_err(err_buf, err_len,
                      "output model tidak valid; tidak mengirim raw saat AI ON.");
            return -1;
        }
        cv::Size small_sz(std::max(1, width / 3), std::max(1, height / 3));
        cv::Mat small_u8, small_f32, guide, mask;
        cv::resize(frame, small_u8, small_sz, 0, 0, cv::INTER_AREA);
        small_u8.convertTo(small_f32, CV_32FC3);
        cv::cvtColor(small_f32, guide, cv::COLOR_BGR2GRAY);
        guide *= (1.0f / 255.0f);

        cv::Mat prob_clamped;
        cv::min(prob, 1.0f, prob_clamped);
        cv::max(prob_clamped, 0.0f, prob_clamped);
        cv::resize(prob_clamped, mask, small_sz);
        cv::ximgproc::guidedFilter(guide, mask, mask, 8, 0.0004);
        cv::min(mask, 1.0f, mask);
        cv::max(mask, 0.0f, mask);

        cv::Mat bg_full, mask_full, inv_mask, blended;
        render_optical_bokeh(small_f32, mask, ctx->bokeh_kernel, cv::Size(width, height), bg_full);
        cv::resize(mask, mask_full, cv::Size(width, height));
        inv_mask = 1.0f - mask_full;
        cv::blendLinear(frame, bg_full, mask_full, inv_mask, blended);
        blended.copyTo(frame);
        return 0;
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("blur gagal: ") + e.what());
        return -1;
    }
}

BpCamFraming* bp_cam_framing_create(const char* model_path, char* err_buf, size_t err_len) {
    if (!model_path) {
        write_err(err_buf, err_len, "model_path null");
        return nullptr;
    }
    try {
        auto ctx = std::make_unique<BpCamFraming>();
        ctx->canvas = cv::Mat::zeros(320, 320, CV_8UC3);
        // Slightly lower score threshold (0.52) prevents false face-loss during
        // head turns or low light, eliminating drop-and-rezoom loops.
        ctx->detector = cv::FaceDetectorYN::create(
            model_path, "", cv::Size(320, 320), 0.52f, 0.3f, 1000,
            cv::dnn::DNN_BACKEND_OPENCV, cv::dnn::DNN_TARGET_CPU);
        cv::Mat probe;
        ctx->detector->detect(ctx->canvas, probe);
        return ctx.release();
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("engine YuNet CPU tidak kompatibel: ") + e.what());
        return nullptr;
    }
}

void bp_cam_framing_destroy(BpCamFraming* ctx) {
    delete ctx;
}

// Center-Stage / Studio-Effects style auto-framing:
// - Fixed gentle 1.22x pan-headroom crop (no zoom-in/zoom-out hunting loop!).
// - Two-state hysteresis FSM: LOCKED (rock-steady deadzone) <-> GLIDING (slow
//   critically-damped cameraman ease with dwell confirmation & 5s occlusion hold).
// out_state: 0 = SEARCHING, 1 = TRACKING, 2 = LOST
int bp_cam_framing_process(BpCamFraming* ctx, uint8_t* bgr, int width, int height,
                           double now_sec, int* out_state, double* out_zoom,
                           char* err_buf, size_t err_len) {
    if (!ctx || !bgr || width <= 0 || height <= 0) {
        write_err(err_buf, err_len, "argumen framing tidak valid");
        return -1;
    }
    try {
        constexpr double kBaseSize = 0.82;  // 1.22x crisp pan headroom (no over-zoom)
        cv::Mat frame(height, width, CV_8UC3, bgr);
        double ratio = std::min(320.0 / width, 320.0 / height);
        int cols = std::max(1, static_cast<int>(std::lround(width * ratio)));
        int rows = std::max(1, static_cast<int>(std::lround(height * ratio)));
        ctx->canvas.setTo(cv::Scalar(0, 0, 0));
        cv::Mat resized;
        cv::resize(frame, resized, cv::Size(cols, rows));
        resized.copyTo(ctx->canvas(cv::Rect(0, 0, cols, rows)));

        double dt = (ctx->last_update < 0.0)
                        ? (1.0 / 30.0)
                        : std::clamp(now_sec - ctx->last_update, 0.001, 0.12);
        ctx->last_update = now_sec;

        cv::Mat faces;
        ctx->detector->detect(ctx->canvas, faces);
        std::vector<std::array<double, 4>> candidates;
        if (!faces.empty()) {
            for (int r = 0; r < faces.rows; ++r) {
                if (faces.cols != 15) {
                    write_err(err_buf, err_len, "output detektor bingkai tidak valid.");
                    return -1;
                }
                for (int c = 0; c < 15; ++c) {
                    if (!std::isfinite(faces.at<float>(r, c))) {
                        write_err(err_buf, err_len, "output detektor bingkai tidak valid.");
                        return -1;
                    }
                }
                double x = faces.at<float>(r, 0);
                double y = faces.at<float>(r, 1);
                double w = faces.at<float>(r, 2);
                double h = faces.at<float>(r, 3);
                double score = faces.at<float>(r, 14);
                if (w <= 0.0 || h <= 0.0) {
                    write_err(err_buf, err_len, "ukuran wajah detektor tidak valid.");
                    return -1;
                }
                double wn = w / cols;
                double hn = h / rows;
                if (score >= 0.52 && wn >= 0.04 && hn >= 0.05 &&
                    x < cols && y < rows && x + w > 0.0 && y + h > 0.0) {
                    candidates.push_back({(x + w * 0.5) / cols, (y + h * 0.5) / rows, wn, hn});
                }
            }
        }

        if (!candidates.empty()) {
            size_t best = 0;
            if (ctx->has_face && ctx->last_seen >= 0.0 && (now_sec - ctx->last_seen) < 3.0) {
                double best_d = 1e18;
                for (size_t i = 0; i < candidates.size(); ++i) {
                    double dx = candidates[i][0] - ctx->smooth_face[0];
                    double dy = candidates[i][1] - ctx->smooth_face[1];
                    double d = dx * dx + dy * dy;
                    if (d < best_d) {
                        best_d = d;
                        best = i;
                    }
                }
            } else {
                double best_area = -1.0;
                for (size_t i = 0; i < candidates.size(); ++i) {
                    double area = candidates[i][2] * candidates[i][3];
                    if (area > best_area) {
                        best_area = area;
                        best = i;
                    }
                }
            }
            const auto& raw = candidates[best];
            if (!ctx->has_face || (now_sec - ctx->last_seen) > 3.0) {
                ctx->smooth_face = raw;
            } else {
                // Strong pre-filter (tau = 0.30s) removes YuNet box jitter before FSM.
                double ema = 1.0 - std::exp(-dt / 0.30);
                for (int i = 0; i < 4; ++i) {
                    ctx->smooth_face[i] += ema * (raw[i] - ctx->smooth_face[i]);
                }
            }
            ctx->has_face = true;
            ctx->last_seen = now_sec;
        }

        int state_code = 0;
        if (ctx->last_seen < 0.0) {
            state_code = 0;  // SEARCHING
        } else if ((now_sec - ctx->last_seen) > 5.0) {
            // Only return to wide full frame after 5 continuous seconds with no face.
            state_code = 2;  // LOST
            ctx->initialized = false;
            ctx->drift_dwell = 0.0;
            ctx->zoom_dwell = 0.0;
            if (std::fabs(ctx->anchor[0] - 0.5) > 1e-4 ||
                std::fabs(ctx->anchor[1] - 0.5) > 1e-4 ||
                std::fabs(ctx->anchor[2] - 1.0) > 1e-4) {
                ctx->anchor = {0.5, 0.5, 1.0};
                ctx->gliding = true;
            }
        } else {
            state_code = 1;  // TRACKING (including 5s occlusion hold)
            if (!ctx->initialized) {
                // One calm initial calibration onto the face at steady 1.22x headroom.
                double sz = (ctx->smooth_face[3] > 0.44)
                                ? std::clamp(ctx->smooth_face[3] / 0.38, kBaseSize, 1.0)
                                : kBaseSize;
                double cx = std::clamp(ctx->smooth_face[0], sz * 0.5, 1.0 - sz * 0.5);
                double cy = std::clamp(ctx->smooth_face[1] + 0.08 * sz, sz * 0.5, 1.0 - sz * 0.5);
                ctx->anchor = {cx, cy, sz};
                ctx->initialized = true;
                ctx->gliding = true;
                ctx->drift_dwell = 0.0;
                ctx->zoom_dwell = 0.0;
            } else {
                // Keep zoom rock-steady at 1.22x; only widen if user leans very close (>44% H)
                // and return slowly only after backing well away (<35% H) with dwell.
                double cur_sz = ctx->anchor[2];
                double face_h = ctx->smooth_face[3];
                if (cur_sz <= kBaseSize + 0.02 && face_h > 0.44) {
                    ctx->zoom_dwell += dt;
                    if (ctx->zoom_dwell >= 1.0) {
                        ctx->anchor[2] = std::clamp(face_h / 0.38, kBaseSize, 1.0);
                        ctx->gliding = true;
                        ctx->zoom_dwell = 0.0;
                    }
                } else if (cur_sz > kBaseSize + 0.02 && face_h < 0.35) {
                    ctx->zoom_dwell += dt;
                    if (ctx->zoom_dwell >= 1.5) {
                        ctx->anchor[2] = kBaseSize;
                        ctx->gliding = true;
                        ctx->zoom_dwell = 0.0;
                    }
                } else {
                    ctx->zoom_dwell = 0.0;
                }

                double sz = ctx->anchor[2];
                double des_cx = std::clamp(ctx->smooth_face[0], sz * 0.5, 1.0 - sz * 0.5);
                double des_cy = std::clamp(ctx->smooth_face[1] + 0.08 * sz, sz * 0.5, 1.0 - sz * 0.5);

                if (ctx->gliding) {
                    // While gliding, gently follow destination so motion lands centered.
                    ctx->anchor[0] = des_cx;
                    ctx->anchor[1] = des_cy;
                } else {
                    // LOCKED tripod deadzone: wider vertically so talking/nodding never bobs.
                    double dx = std::fabs(des_cx - ctx->anchor[0]);
                    double dy = std::fabs(des_cy - ctx->anchor[1]);
                    if (dx > 0.065 || dy > 0.085) {
                        ctx->drift_dwell += dt;
                        if (ctx->drift_dwell >= 0.38) {
                            ctx->anchor[0] = des_cx;
                            ctx->anchor[1] = des_cy;
                            ctx->gliding = true;
                            ctx->drift_dwell = 0.0;
                        }
                    } else {
                        ctx->drift_dwell = std::max(0.0, ctx->drift_dwell - dt * 1.5);
                    }
                }
            }
        }

        if (ctx->gliding) {
            // Critically-damped smooth cameraman glide (zero overshoot, calm speed).
            for (int i = 0; i < 3; ++i) {
                double omega = (i < 2) ? 1.65 : 1.25;
                double max_vel = (i < 2) ? 0.14 : 0.10;
                double max_acc = (i < 2) ? 0.30 : 0.18;
                double err = ctx->anchor[i] - ctx->view[i];
                double acc = omega * omega * err - 2.0 * omega * ctx->vel[i];
                acc = std::clamp(acc, -max_acc, max_acc);
                ctx->vel[i] = std::clamp(ctx->vel[i] + acc * dt, -max_vel, max_vel);
                ctx->view[i] += ctx->vel[i] * dt;
            }
            double sz = std::clamp(ctx->view[2], kBaseSize, 1.0);
            ctx->view[0] = std::clamp(ctx->view[0], sz * 0.5, 1.0 - sz * 0.5);
            ctx->view[1] = std::clamp(ctx->view[1], sz * 0.5, 1.0 - sz * 0.5);
            ctx->view[2] = sz;

            bool settled =
                std::fabs(ctx->anchor[0] - ctx->view[0]) < 0.010 &&
                std::fabs(ctx->anchor[1] - ctx->view[1]) < 0.012 &&
                std::fabs(ctx->anchor[2] - ctx->view[2]) < 0.006 &&
                std::fabs(ctx->vel[0]) < 0.008 &&
                std::fabs(ctx->vel[1]) < 0.008 &&
                std::fabs(ctx->vel[2]) < 0.006;
            if (settled) {
                ctx->vel = {0.0, 0.0, 0.0};
                ctx->gliding = false;
            }
        }

        if (out_state) *out_state = state_code;
        if (out_zoom) *out_zoom = 1.0 / ctx->view[2];

        if (ctx->view[2] < 0.999) {
            cv::Mat m = cv::getRotationMatrix2D(cv::Point2f(0.0f, 0.0f), 0.0, ctx->view[2]);
            m.at<double>(0, 2) = (ctx->view[0] - ctx->view[2] * 0.5) * width + (ctx->view[2] - 1.0) * 0.5;
            m.at<double>(1, 2) = (ctx->view[1] - ctx->view[2] * 0.5) * height + (ctx->view[2] - 1.0) * 0.5;
            cv::Mat warped;
            cv::warpAffine(frame, warped, m, cv::Size(width, height),
                           cv::INTER_CUBIC | cv::WARP_INVERSE_MAP, cv::BORDER_REPLICATE);
            warped.copyTo(frame);
        }
        return 0;
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("framing gagal: ") + e.what());
        return -1;
    }
}

BpCamEye* bp_cam_eye_create(const char* model_path, char* err_buf, size_t err_len) {
    if (!model_path) {
        write_err(err_buf, err_len, "model_path null");
        return nullptr;
    }
    const char* candidates[] = {
        "/usr/lib/libmediapipe.so",
        "/usr/lib/python3.14/site-packages/mediapipe/tasks/c/libmediapipe.so",
        "libmediapipe.so",
    };
    void* dl = nullptr;
    for (const char* path : candidates) {
        dl = dlopen(path, RTLD_NOW | RTLD_LOCAL | RTLD_NODELETE);
        if (dl) break;
    }
    if (!dl) {
        write_err(err_buf, err_len, "libmediapipe.so tidak ditemukan untuk eye contact CPU.");
        return nullptr;
    }
    auto ctx = std::make_unique<BpCamEye>();
    ctx->dl_handle = dl;
    auto load_sym = [&](const char* name) -> void* { return dlsym(dl, name); };
    ctx->img_create = reinterpret_cast<FnMpImageCreateFromUint8Data>(load_sym("MpImageCreateFromUint8Data"));
    ctx->img_free = reinterpret_cast<FnMpImageFree>(load_sym("MpImageFree"));
    auto create_lm = reinterpret_cast<FnMpFaceLandmarkerCreate>(load_sym("MpFaceLandmarkerCreate"));
    ctx->detect_video =
        reinterpret_cast<FnMpFaceLandmarkerDetectForVideo>(load_sym("MpFaceLandmarkerDetectForVideo"));
    ctx->close_result =
        reinterpret_cast<FnMpFaceLandmarkerCloseResult>(load_sym("MpFaceLandmarkerCloseResult"));
    ctx->close_lm = reinterpret_cast<FnMpFaceLandmarkerClose>(load_sym("MpFaceLandmarkerClose"));
    if (!ctx->img_create || !ctx->img_free || !create_lm || !ctx->detect_video ||
        !ctx->close_result || !ctx->close_lm) {
        write_err(err_buf, err_len, "simbol C API MediaPipe FaceLandmarker tidak lengkap.");
        return nullptr;
    }

    MpFaceLandmarkerOptionsC opts{};
    opts.base_options.model_asset_path = model_path;
    opts.base_options.file_descriptor = -1;
    opts.base_options.delegate = 0;  // CPU
    opts.running_mode = 2;           // VIDEO
    opts.num_faces = 1;
    opts.min_face_detection_confidence = 0.5f;
    opts.min_face_presence_confidence = 0.5f;
    opts.min_tracking_confidence = 0.5f;
    opts.output_face_blendshapes = false;
    opts.output_facial_transformation_matrixes = false;
    opts.result_callback = nullptr;

    char* mp_err = nullptr;
    int status = create_lm(&opts, &ctx->mp_handle, &mp_err);
    if (status != 0 || !ctx->mp_handle) {
        write_err(err_buf, err_len,
                  std::string("provider eye contact CPU tidak siap: ") +
                      (mp_err ? mp_err : "create gagal"));
        return nullptr;
    }
    return ctx.release();
}

void bp_cam_eye_reset(BpCamEye* ctx) {
    if (ctx) ctx->reset();
}

void bp_cam_eye_destroy(BpCamEye* ctx) {
    delete ctx;
}

// out_state: 0 = NO_FACE, 1 = FACE_FOUND
int bp_cam_eye_process(BpCamEye* ctx, uint8_t* bgr, int width, int height, double now_sec,
                       int* out_state, char* err_buf, size_t err_len) {
    if (!ctx || !bgr || width <= 0 || height <= 0) {
        write_err(err_buf, err_len, "argumen eye contact tidak valid");
        return -1;
    }
    try {
        cv::Mat frame(height, width, CV_8UC3, bgr);
        double scale = std::min(1.0, 640.0 / std::max(width, height));
        cv::Mat small;
        if (scale < 1.0) {
            cv::resize(frame, small,
                       cv::Size(std::max(1, static_cast<int>(std::lround(width * scale))),
                                std::max(1, static_cast<int>(std::lround(height * scale)))));
        } else {
            small = frame;
        }
        cv::Mat rgb;
        cv::cvtColor(small, rgb, cv::COLOR_BGR2RGB);
        if (!rgb.isContinuous()) rgb = rgb.clone();

        void* mp_img = nullptr;
        char* mp_err = nullptr;
        int st = ctx->img_create(1 /* SRGB */, rgb.cols, rgb.rows, rgb.data,
                                 static_cast<int>(rgb.total() * rgb.elemSize()), &mp_img, &mp_err);
        if (st != 0 || !mp_img) {
            write_err(err_buf, err_len, "MpImageCreateFromUint8Data gagal");
            return -1;
        }
        ctx->stamp_ms = std::max(ctx->stamp_ms + 1, static_cast<int64_t>(now_sec * 1000.0));
        MpFaceLandmarkerResultC result{};
        st = ctx->detect_video(ctx->mp_handle, mp_img, nullptr, ctx->stamp_ms, &result, &mp_err);
        ctx->img_free(mp_img);
        if (st != 0) {
            write_err(err_buf, err_len, "MpFaceLandmarkerDetectForVideo gagal");
            return -1;
        }

        bool found = result.face_landmarks_count > 0 && result.face_landmarks != nullptr &&
                     result.face_landmarks[0].landmarks_count >= 478;
        if (out_state) *out_state = found ? 1 : 0;

        if (!found) {
            ctx->reset();
            ctx->close_result(&result);
            return 0;
        }

        const MpNormalizedLandmarkC* lm = result.face_landmarks[0].landmarks;
        EyeGeometry eyes[2];
        bool ok = measure_eye(lm, kLeftEye, kLeftIris, width, height, eyes[0]) &&
                  measure_eye(lm, kRightEye, kRightIris, width, height, eyes[1]);
        if (!ok) {
            ctx->reset();
            ctx->close_result(&result);
            return 0;
        }

        float pair_weight = std::min(eyes[0].correction_weight, eyes[1].correction_weight);
        if (pair_weight <= 0.0f) {
            ctx->reset();
            ctx->close_result(&result);
            return 0;
        }

        float w_sum = eyes[0].width + eyes[1].width;
        cv::Point2f shared_gaze =
            (eyes[0].normalized_offset * eyes[0].width + eyes[1].normalized_offset * eyes[1].width) *
            (1.0f / std::max(w_sum, 1e-6f));
        cv::Point2f disparity = eyes[0].normalized_offset - eyes[1].normalized_offset;
        float agreement = 1.0f;
        if (ctx->has_prev_disp) {
            cv::Point2f dc(std::fabs(disparity.x - ctx->prev_disparity.x),
                           std::fabs(disparity.y - ctx->prev_disparity.y));
            float instab = std::max(dc.x / 0.06f, dc.y / 0.08f);
            agreement = std::clamp(1.0f - instab, 0.0f, 1.0f);
        }
        ctx->prev_disparity = disparity;
        ctx->has_prev_disp = true;

        float interocular = std::fabs(eyes[1].eye_center.x - eyes[0].eye_center.x);
        float eye_mid = (eyes[0].eye_center.x + eyes[1].eye_center.x) * 0.5f;
        // Aim iris slightly above vertical eye midpoint (-0.06) to match top-bezel webcam lens.
        cv::Point2f cam_target(0.0f, -0.06f);
        if (interocular >= 8.0f) {
            float nose_x = lm[kNoseTip].x * static_cast<float>(width);
            float yaw = (nose_x - eye_mid) / interocular;
            if (std::isfinite(yaw)) {
                float sign = (yaw > 0.0f) ? 1.0f : ((yaw < 0.0f) ? -1.0f : 0.0f);
                yaw = sign * std::max(0.0f, std::fabs(yaw) - 0.03f);
                cam_target.x = std::clamp(-yaw * 0.34f, -0.10f, 0.10f);
            }
        }

        cv::Point2f raw_corr = cam_target - shared_gaze;
        if (!ctx->has_smooth) {
            ctx->smoothed_correction = raw_corr;
            ctx->has_smooth = true;
        } else {
            float response = 0.35f + agreement * 0.30f;
            ctx->smoothed_correction =
                ctx->smoothed_correction * (1.0f - response) + raw_corr * response;
        }

        // Real visible iris-relocation strength (0.85) with stationary eyelids and
        // realistic upward screen-reading allowance (up to 55% of eye aperture height).
        float strength = 0.85f;
        float confidence = 0.70f + agreement * 0.30f;
        float scale_factor = strength * pair_weight * confidence;

        for (int i = 0; i < 2; ++i) {
            cv::Point2f residual = eyes[i].normalized_offset - shared_gaze;
            cv::Point2f norm_shift(
                (ctx->smoothed_correction.x - residual.x * 0.12f) * scale_factor,
                (ctx->smoothed_correction.y - residual.y * 0.12f) * scale_factor);
            float lim_x = std::max(2.0f, eyes[i].width * 0.32f);
            float lim_y_up = std::max(2.0f, eyes[i].height * 0.55f);
            float lim_y_down = std::max(1.0f, eyes[i].height * 0.25f);
            float sx = std::clamp(norm_shift.x * eyes[i].width, -lim_x, lim_x);
            float sy = std::clamp(norm_shift.y * eyes[i].height, -lim_y_up, lim_y_down);
            redirect_eye_iris(frame, eyes[i], sx, sy);
        }

        ctx->close_result(&result);
        return 0;
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("eye contact gagal: ") + e.what());
        return -1;
    }
}

// Native C++ PP-OCRv3 DB text detector + PP-OCRv5 Latin recognizer (zero Python).
// Parses a flat JSON array of UTF-8 strings from `chars_json_path` and writes
// newline-separated recognized lines into `out_buf`. Returns 0 on success (even
// if empty, letting caller fall back to Tesseract), -1 on hard error.
int bp_ocr_recognize(const char* image_path,
                     const char* det_model_path,
                     const char* rec_model_path,
                     const char* chars_json_path,
                     char* out_buf,
                     size_t out_len,
                     char* err_buf,
                     size_t err_len) {
    if (!image_path || !det_model_path || !rec_model_path || !chars_json_path ||
        !out_buf || out_len == 0) {
        write_err(err_buf, err_len, "argumen OCR tidak valid");
        return -1;
    }
    out_buf[0] = '\0';
    try {
        cv::setNumThreads(2);
        cv::ocl::setUseOpenCL(false);

        // Parse simple JSON array of strings `["a","b",...]` for CTC character table.
        std::ifstream jf(chars_json_path, std::ios::binary);
        if (!jf) {
            write_err(err_buf, err_len, "latin-characters.json tidak dapat dibaca");
            return -1;
        }
        std::ostringstream jss;
        jss << jf.rdbuf();
        std::string jraw = jss.str();
        std::vector<std::string> chars;
        chars.emplace_back("");  // CTC blank at index 0
        size_t pos = 0;
        while (pos < jraw.size()) {
            size_t q = jraw.find('"', pos);
            if (q == std::string::npos) break;
            ++q;
            std::string tok;
            while (q < jraw.size() && jraw[q] != '"') {
                if (jraw[q] == '\\' && q + 1 < jraw.size()) {
                    char esc = jraw[++q];
                    if (esc == 'u' && q + 4 < jraw.size()) {
                        unsigned int cp = 0;
                        std::istringstream hs(jraw.substr(q + 1, 4));
                        hs >> std::hex >> cp;
                        q += 4;
                        if (cp < 0x80) {
                            tok.push_back(static_cast<char>(cp));
                        } else if (cp < 0x800) {
                            tok.push_back(static_cast<char>(0xC0 | (cp >> 6)));
                            tok.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
                        } else {
                            tok.push_back(static_cast<char>(0xE0 | (cp >> 12)));
                            tok.push_back(static_cast<char>(0x80 | ((cp >> 6) & 0x3F)));
                            tok.push_back(static_cast<char>(0x80 | (cp & 0x3F)));
                        }
                    } else if (esc == 'n') {
                        tok.push_back('\n');
                    } else if (esc == 't') {
                        tok.push_back('\t');
                    } else if (esc == 'r') {
                        tok.push_back('\r');
                    } else {
                        tok.push_back(esc);
                    }
                } else {
                    tok.push_back(jraw[q]);
                }
                ++q;
            }
            chars.push_back(tok);
            pos = (q < jraw.size()) ? (q + 1) : jraw.size();
        }
        chars.emplace_back(" ");

        cv::Mat image = cv::imread(image_path, cv::IMREAD_COLOR);
        if (image.empty()) {
            write_err(err_buf, err_len, "gambar tidak dapat dibaca");
            return -1;
        }
        int height = image.rows;
        int width = image.cols;
        double scale = std::min(2.0, 1280.0 / static_cast<double>(std::max(height, width)));
        int det_w = std::max(32, static_cast<int>(std::ceil(width * scale / 32.0)) * 32);
        int det_h = std::max(32, static_cast<int>(std::ceil(height * scale / 32.0)) * 32);

        cv::dnn::Net det_net = cv::dnn::readNet(det_model_path);
        cv::dnn::TextDetectionModel_DB detector(det_net);
        detector.setBinaryThreshold(0.3f);
        detector.setPolygonThreshold(0.5f);
        detector.setUnclipRatio(2.0);
        detector.setMaxCandidates(101);
        detector.setInputSize(cv::Size(det_w, det_h));
        detector.setInputMean(cv::Scalar(123.675, 116.28, 103.53));
        detector.setInputScale(cv::Scalar(1.0 / (255.0 * 0.229),
                                          1.0 / (255.0 * 0.224),
                                          1.0 / (255.0 * 0.225)));

        cv::Mat det_img;
        cv::resize(image, det_img, cv::Size(det_w, det_h));
        std::vector<std::vector<cv::Point>> boxes;
        std::vector<float> scores;
        detector.detect(det_img, boxes, scores);
        if (boxes.size() > 100) {
            write_err(err_buf, err_len, "terlalu banyak blok tulisan; pilih area lebih kecil.");
            return -1;
        }

        struct CropLine {
            float cy;
            float cx;
            cv::Mat gray;
        };
        std::vector<CropLine> lines;
        float sx = static_cast<float>(width) / static_cast<float>(det_w);
        float sy = static_cast<float>(height) / static_cast<float>(det_h);

        for (size_t i = 0; i < boxes.size(); ++i) {
            if (i < scores.size() && scores[i] < 0.5f) continue;
            if (boxes[i].size() != 4) continue;
            std::array<cv::Point2f, 4> pts;
            for (int k = 0; k < 4; ++k) {
                pts[k] = cv::Point2f(boxes[i][k].x * sx, boxes[i][k].y * sy);
            }
            auto sum_idx = [&](bool find_max) {
                int idx = 0;
                for (int k = 1; k < 4; ++k) {
                    float a = pts[k].x + pts[k].y;
                    float b = pts[idx].x + pts[idx].y;
                    if (find_max ? (a > b) : (a < b)) idx = k;
                }
                return idx;
            };
            auto diff_idx = [&](bool find_max) {
                int idx = 0;
                for (int k = 1; k < 4; ++k) {
                    float a = pts[k].y - pts[k].x;
                    float b = pts[idx].y - pts[idx].x;
                    if (find_max ? (a > b) : (a < b)) idx = k;
                }
                return idx;
            };
            cv::Point2f q[4] = {
                pts[sum_idx(false)],
                pts[diff_idx(false)],
                pts[sum_idx(true)],
                pts[diff_idx(true)],
            };
            float outw = std::max(static_cast<float>(cv::norm(q[1] - q[0])),
                                  static_cast<float>(cv::norm(q[2] - q[3])));
            float outh = std::max(static_cast<float>(cv::norm(q[3] - q[0])),
                                  static_cast<float>(cv::norm(q[2] - q[1])));
            if (std::min(outw, outh) < 3.0f || !std::isfinite(outw) || !std::isfinite(outh)) {
                continue;
            }
            float factor = std::clamp(42.0f / outh, 1.0f, 4.0f);
            int ww = std::max(1, static_cast<int>(std::lround(outw * factor)));
            int hh = std::max(1, static_cast<int>(std::lround(outh * factor)));
            if (static_cast<int64_t>(ww) * hh > 4 * 1024 * 1024) continue;

            cv::Point2f dst_pts[4] = {
                {0.0f, 0.0f},
                {static_cast<float>(ww - 1), 0.0f},
                {static_cast<float>(ww - 1), static_cast<float>(hh - 1)},
                {0.0f, static_cast<float>(hh - 1)},
            };
            cv::Mat M = cv::getPerspectiveTransform(q, dst_pts);
            cv::Mat warped, gray;
            cv::warpPerspective(image, warped, M, cv::Size(ww, hh), cv::INTER_CUBIC,
                                cv::BORDER_REPLICATE);
            cv::cvtColor(warped, gray, cv::COLOR_BGR2GRAY);
            // Invert dark-background text for uniform dark-on-light recognition.
            cv::Scalar mean_val = cv::mean(gray);
            if (mean_val[0] < 120.0) {
                gray = 255 - gray;
            }
            float cy = (q[0].y + q[1].y + q[2].y + q[3].y) * 0.25f;
            float cx = (q[0].x + q[1].x + q[2].x + q[3].x) * 0.25f;
            lines.push_back({cy, cx, gray});
        }

        std::sort(lines.begin(), lines.end(), [](const CropLine& a, const CropLine& b) {
            if (std::fabs(a.cy - b.cy) > 12.0f) return a.cy < b.cy;
            return a.cx < b.cx;
        });

        cv::dnn::Net rec_net = cv::dnn::readNet(rec_model_path);
        std::string result;
        for (const auto& item : lines) {
            int lh = item.gray.rows;
            int lw = item.gray.cols;
            if (lh <= 0 || lw <= 0) continue;
            int rw = static_cast<int>(std::ceil(48.0 * static_cast<double>(lw) / lh));
            if (rw <= 0 || rw > 2048) continue;
            int tw = std::max(320, static_cast<int>(std::ceil(rw / 32.0)) * 32);

            cv::Mat resized;
            cv::resize(item.gray, resized, cv::Size(rw, 48));
            int dims[4] = {1, 3, 48, tw};
            cv::Mat blob(4, dims, CV_32FC1, cv::Scalar(0.0f));
            for (int r = 0; r < 48; ++r) {
                const uint8_t* src_row = resized.ptr<uint8_t>(r);
                for (int ch = 0; ch < 3; ++ch) {
                    float* dst_row = blob.ptr<float>(0, ch, r);
                    for (int c = 0; c < rw; ++c) {
                        dst_row[c] = static_cast<float>(src_row[c]) / 127.5f - 1.0f;
                    }
                }
            }

            rec_net.setInput(blob);
            cv::Mat pred = rec_net.forward();
            if (pred.dims != 3 || pred.size[0] != 1 ||
                static_cast<size_t>(pred.size[2]) != chars.size()) {
                continue;
            }
            int steps = pred.size[1];
            int vocab = pred.size[2];
            std::string line_text;
            double conf_sum = 0.0;
            int conf_cnt = 0;
            int prev = -1;
            for (int t = 0; t < steps; ++t) {
                const float* logits = pred.ptr<float>(0, t);
                int best_idx = 0;
                float best_val = logits[0];
                for (int v = 1; v < vocab; ++v) {
                    if (logits[v] > best_val) {
                        best_val = logits[v];
                        best_idx = v;
                    }
                }
                if (best_idx > 0 && best_idx != prev) {
                    line_text += chars[static_cast<size_t>(best_idx)];
                    conf_sum += static_cast<double>(best_val);
                    ++conf_cnt;
                }
                prev = best_idx;
            }
            // Trim whitespace
            size_t s = line_text.find_first_not_of(" \t\r\n");
            size_t e = line_text.find_last_not_of(" \t\r\n");
            if (s != std::string::npos && conf_cnt > 0 && (conf_sum / conf_cnt) >= 0.5) {
                if (!result.empty()) result.push_back('\n');
                result += line_text.substr(s, e - s + 1);
            }
        }

        size_t copy_n = std::min(out_len - 1, result.size());
        std::memcpy(out_buf, result.data(), copy_n);
        out_buf[copy_n] = '\0';
        return 0;
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("engine OCR gagal: ") + e.what());
        return -1;
    }
}

}  // extern "C"
