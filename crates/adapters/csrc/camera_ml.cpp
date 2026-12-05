#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <dlfcn.h>
#include <memory>
#include <string>
#include <vector>

#include <opencv2/core.hpp>
#include <opencv2/core/ocl.hpp>
#include <opencv2/dnn.hpp>
#include <opencv2/geometry/2d.hpp>
#include <opencv2/imgproc.hpp>
#include <opencv2/objdetect/face.hpp>
#include <opencv2/ximgproc/edge_filter.hpp>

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

    float iris_x = 0.0f, iris_y = 0.0f;
    for (int i = 0; i < 5; ++i) {
        float x = lm[iris_idx[i]].x * static_cast<float>(img_w);
        float y = lm[iris_idx[i]].y * static_cast<float>(img_h);
        if (!std::isfinite(x) || !std::isfinite(y)) return false;
        iris_x += x;
        iris_y += y;
    }
    iris_x /= 5.0f;
    iris_y /= 5.0f;

    float eye_w = max_x - min_x;
    float eye_h = max_y - min_y;
    if (eye_w < 8.0f || eye_h < 2.0f) return false;
    if (eye_h / std::max(eye_w, 1.0f) < 0.12f) return false;

    cv::Rect rect = cv::boundingRect(rounded);
    int pad = std::max({static_cast<int>(std::lround(eye_w * 0.12f)),
                        static_cast<int>(std::lround(eye_h * 0.75f)), 4});
    int x1 = std::max(0, rect.x - pad);
    int y1 = std::max(0, rect.y - pad);
    int x2 = std::min(img_w, rect.x + rect.width + pad);
    int y2 = std::min(img_h, rect.y + rect.height + pad);
    if (x2 - x1 < 10 || y2 - y1 < 8) return false;

    cv::Point2f center((min_x + max_x) * 0.5f, (min_y + max_y) * 0.5f);
    cv::Point2f offset((iris_x - center.x) / eye_w, (iris_y - center.y) / eye_h);
    float weight = std::min(smooth_falloff(std::fabs(offset.x), 0.28f, 0.44f),
                            smooth_falloff(std::fabs(offset.y), 0.34f, 0.55f));
    out.eye_center = center;
    out.normalized_offset = offset;
    out.width = eye_w;
    out.height = eye_h;
    out.x1 = x1;
    out.y1 = y1;
    out.x2 = x2;
    out.y2 = y2;
    out.correction_weight = weight;
    return true;
}

void warp_eye(cv::Mat& frame, const EyeGeometry& eye, float shift_x, float shift_y) {
    if (std::fabs(shift_x) < 0.2f && std::fabs(shift_y) < 0.2f) return;
    cv::Rect roi_rect(eye.x1, eye.y1, eye.x2 - eye.x1, eye.y2 - eye.y1);
    cv::Mat eye_roi = frame(roi_rect).clone();
    cv::Mat matrix = cv::Mat::zeros(2, 3, CV_32FC1);
    matrix.at<float>(0, 0) = 1.0f;
    matrix.at<float>(0, 2) = shift_x;
    matrix.at<float>(1, 1) = 1.0f;
    matrix.at<float>(1, 2) = shift_y;
    cv::Mat warped;
    cv::warpAffine(eye_roi, warped, matrix, eye_roi.size(), cv::INTER_LINEAR,
                   cv::BORDER_REFLECT_101);

    cv::Mat mask = cv::Mat::zeros(eye_roi.size(), CV_32FC1);
    std::vector<cv::Point> local_pts(16);
    for (int i = 0; i < 16; ++i) {
        local_pts[i] =
            cv::Point(static_cast<int>(std::lrint(eye.eye_points[i].x - eye.x1)),
                      static_cast<int>(std::lrint(eye.eye_points[i].y - eye.y1)));
    }
    std::vector<cv::Point> hull;
    cv::convexHull(local_pts, hull);
    cv::fillConvexPoly(mask, hull, cv::Scalar(1.0));
    double sigma = std::clamp(static_cast<double>(eye.height) * 0.18, 0.6, 2.5);
    cv::GaussianBlur(mask, mask, cv::Size(0, 0), sigma, sigma);
    cv::threshold(mask, mask, 1.0, 1.0, cv::THRESH_TRUNC);
    cv::max(mask, 0.0f, mask);

    cv::Mat inv_mask = 1.0f - mask;
    cv::Mat blended;
    cv::blendLinear(warped, eye_roi, mask, inv_mask, blended);
    blended.copyTo(frame(roi_rect));
}

}  // namespace

struct BpCamBlur {
    cv::dnn::Net net;
};

struct BpCamFraming {
    cv::Ptr<cv::FaceDetectorYN> detector;
    cv::Mat canvas;
    std::array<double, 3> view = {0.5, 0.5, 1.0};
    std::array<double, 3> target = {0.5, 0.5, 1.0};
    std::array<double, 3> prev_target = {0.5, 0.5, 1.0};
    std::array<double, 3> speed = {0.0, 0.0, 0.0};
    bool has_face = false;
    std::array<double, 4> face = {0.0, 0.0, 0.0, 0.0};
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
        cv::setNumThreads(2);
        cv::ocl::setUseOpenCL(false);
        auto ctx = std::make_unique<BpCamBlur>();
#if CV_VERSION_MAJOR >= 5
        ctx->net = cv::dnn::readNetFromTFLite(cv::String(model_path), cv::dnn::ENGINE_OPENCV);
#else
        ctx->net = cv::dnn::readNetFromTFLite(cv::String(model_path));
        ctx->net.setPreferableBackend(cv::dnn::DNN_BACKEND_OPENCV);
        ctx->net.setPreferableTarget(cv::dnn::DNN_TARGET_CPU);
#endif
        return ctx.release();
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("OpenCV TFLite gagal: ") + e.what());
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
        cv::Size half(std::max(1, width / 2), std::max(1, height / 2));
        cv::Size quarter(std::max(1, width / 4), std::max(1, height / 4));

        cv::Mat half_u8, image, guide, mask;
        cv::resize(frame, half_u8, half, 0, 0, cv::INTER_AREA);
        half_u8.convertTo(image, CV_32FC3);
        cv::cvtColor(image, guide, cv::COLOR_BGR2GRAY);
        guide *= (1.0f / 255.0f);

        cv::Mat prob_clamped;
        cv::min(prob, 1.0f, prob_clamped);
        cv::max(prob_clamped, 0.0f, prob_clamped);
        cv::resize(prob_clamped, mask, half);
        cv::ximgproc::guidedFilter(guide, mask, mask, 8, 0.0004);
        cv::min(mask, 1.0f, mask);
        cv::max(mask, 0.0f, mask);

        cv::Mat weight = (1.0f - mask).mul(1.0f - mask);
        std::vector<cv::Mat> chans;
        cv::split(image, chans);
        for (auto& c : chans) c = c.mul(weight);
        cv::Mat weighted_img;
        cv::merge(chans, weighted_img);

        cv::Mat colour_q, weight_q;
        cv::resize(weighted_img, colour_q, quarter, 0, 0, cv::INTER_AREA);
        cv::resize(weight, weight_q, quarter, 0, 0, cv::INTER_AREA);
        cv::GaussianBlur(colour_q, colour_q, cv::Size(0, 0), 3.0);
        cv::GaussianBlur(weight_q, weight_q, cv::Size(0, 0), 3.0);
        cv::max(weight_q, 1e-6f, weight_q);

        cv::split(colour_q, chans);
        for (auto& c : chans) {
            c /= weight_q;
            cv::min(c, 255.0f, c);
            cv::max(c, 0.0f, c);
        }
        cv::Mat bg_f, bg_u8, bg_full, mask_full, inv_mask, blended;
        cv::merge(chans, bg_f);
        bg_f.convertTo(bg_u8, CV_8UC3);
        cv::resize(bg_u8, bg_full, cv::Size(width, height));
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
        ctx->detector = cv::FaceDetectorYN::create(
            model_path, "", cv::Size(320, 320), 0.75f, 0.3f, 1000,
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

// out_state: 0 = SEARCHING, 1 = TRACKING, 2 = LOST
int bp_cam_framing_process(BpCamFraming* ctx, uint8_t* bgr, int width, int height,
                           double now_sec, int* out_state, double* out_zoom,
                           char* err_buf, size_t err_len) {
    if (!ctx || !bgr || width <= 0 || height <= 0) {
        write_err(err_buf, err_len, "argumen framing tidak valid");
        return -1;
    }
    try {
        cv::Mat frame(height, width, CV_8UC3, bgr);
        double ratio = std::min(320.0 / width, 320.0 / height);
        int cols = std::max(1, static_cast<int>(std::lround(width * ratio)));
        int rows = std::max(1, static_cast<int>(std::lround(height * ratio)));
        ctx->canvas.setTo(cv::Scalar(0, 0, 0));
        cv::Mat resized;
        cv::resize(frame, resized, cv::Size(cols, rows));
        resized.copyTo(ctx->canvas(cv::Rect(0, 0, cols, rows)));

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
                if (score >= 0.75 && x < cols && y < rows && x + w > 0.0 && y + h > 0.0) {
                    candidates.push_back({x / cols, y / rows, w / cols, h / rows});
                }
            }
        }

        if (!candidates.empty()) {
            size_t best = 0;
            if (ctx->has_face && ctx->last_seen >= 0.0 && (now_sec - ctx->last_seen) < 1.2) {
                double ox = ctx->face[0] + ctx->face[2] * 0.5;
                double oy = ctx->face[1] + ctx->face[3] * 0.5;
                double best_d = 1e18;
                for (size_t i = 0; i < candidates.size(); ++i) {
                    double dx = (candidates[i][0] + candidates[i][2] * 0.5) - ox;
                    double dy = (candidates[i][1] + candidates[i][3] * 0.5) - oy;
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
            ctx->face = candidates[best];
            ctx->has_face = true;
            ctx->last_seen = now_sec;
        }

        int state_code = 0;
        if (ctx->last_seen < 0.0 || (now_sec - ctx->last_seen) > 0.8) {
            ctx->target = {0.5, 0.5, 1.0};
            state_code = (ctx->last_seen < 0.0) ? 0 : 2;
        } else {
            double x = ctx->face[0], y = ctx->face[1], w = ctx->face[2], h = ctx->face[3];
            double size = std::clamp(h / 0.28, 2.0 / 3.0, 1.0);
            double cx = std::clamp(x + w * 0.5, size * 0.5, 1.0 - size * 0.5);
            double cy = std::clamp(y + h * 0.5 + 0.15 * size, size * 0.5, 1.0 - size * 0.5);
            ctx->target = {cx, cy, size};
            state_code = 1;
        }

        double dt = (ctx->last_update < 0.0)
                        ? (1.0 / 30.0)
                        : std::clamp(now_sec - ctx->last_update, 0.0, 0.1);
        ctx->last_update = now_sec;
        if (dt > 0.0) {
            double deriv_alpha = 1.0 / (1.0 + 0.05 / dt);
            std::array<double, 3> next_view{};
            for (int i = 0; i < 3; ++i) {
                ctx->speed[i] += deriv_alpha * ((ctx->target[i] - ctx->prev_target[i]) / dt - ctx->speed[i]);
                double cutoff = std::min(15.0, 2.0 + 18.0 * std::fabs(ctx->speed[i]));
                double alpha = 1.0 / (1.0 + 1.0 / (2.0 * M_PI * cutoff * dt));
                double limit = (i < 2 ? 1.8 : 0.95) * dt;
                double step = std::clamp(alpha * (ctx->target[i] - ctx->view[i]), -limit, limit);
                next_view[i] = ctx->view[i] + step;
            }
            ctx->prev_target = ctx->target;
            double sz = std::clamp(next_view[2], 2.0 / 3.0, 1.0);
            ctx->view = {std::clamp(next_view[0], sz * 0.5, 1.0 - sz * 0.5),
                         std::clamp(next_view[1], sz * 0.5, 1.0 - sz * 0.5), sz};
        }

        if (out_state) *out_state = state_code;
        if (out_zoom) *out_zoom = 1.0 / ctx->view[2];

        if (ctx->view[2] < 1.0) {
            cv::Mat m = cv::getRotationMatrix2D(cv::Point2f(0.0f, 0.0f), 0.0, ctx->view[2]);
            m.at<double>(0, 2) = (ctx->view[0] - ctx->view[2] * 0.5) * width + (ctx->view[2] - 1.0) * 0.5;
            m.at<double>(1, 2) = (ctx->view[1] - ctx->view[2] * 0.5) * height + (ctx->view[2] - 1.0) * 0.5;
            cv::Mat warped;
            cv::warpAffine(frame, warped, m, cv::Size(width, height),
                           cv::INTER_LINEAR | cv::WARP_INVERSE_MAP, cv::BORDER_REPLICATE);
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
        cv::Point2f cam_target(0.0f, 0.0f);
        if (interocular >= 8.0f) {
            float nose_x = lm[kNoseTip].x * static_cast<float>(width);
            float yaw = (nose_x - eye_mid) / interocular;
            if (std::isfinite(yaw)) {
                float sign = (yaw > 0.0f) ? 1.0f : ((yaw < 0.0f) ? -1.0f : 0.0f);
                yaw = sign * std::max(0.0f, std::fabs(yaw) - 0.03f);
                cam_target.x = std::clamp(-yaw * 0.32f, -0.08f, 0.08f);
            }
        }

        cv::Point2f raw_corr = cam_target - shared_gaze;
        if (!ctx->has_smooth) {
            ctx->smoothed_correction = raw_corr;
            ctx->has_smooth = true;
        } else {
            float response = 0.40f + agreement * 0.40f;
            ctx->smoothed_correction =
                ctx->smoothed_correction * (1.0f - response) + raw_corr * response;
        }

        float strength = std::sqrt(0.45f);
        float confidence = 0.65f + agreement * 0.35f;
        float scale_factor = strength * pair_weight * confidence;

        for (int i = 0; i < 2; ++i) {
            float outward = (eyes[i].eye_center.x < eye_mid) ? -1.0f : 1.0f;
            cv::Point2f residual = eyes[i].normalized_offset - shared_gaze;
            cv::Point2f norm_shift(
                (ctx->smoothed_correction.x + outward * 0.025f - residual.x * 0.15f) * scale_factor,
                (ctx->smoothed_correction.y - residual.y * 0.15f) * scale_factor);
            float lim_x = std::max(1.0f, eyes[i].width * 0.22f);
            float lim_y = std::max(0.75f, eyes[i].height * 0.22f);
            float sx = std::clamp(norm_shift.x * eyes[i].width, -lim_x, lim_x);
            float sy = std::clamp(norm_shift.y * eyes[i].height, -lim_y, lim_y);
            warp_eye(frame, eyes[i], sx, sy);
        }

        ctx->close_result(&result);
        return 0;
    } catch (const std::exception& e) {
        write_err(err_buf, err_len, std::string("eye contact gagal: ") + e.what());
        return -1;
    }
}

}  // extern "C"
