/* Picom public backend API 2.0: translate only the final composed image.
 * No RandR, KMS, mode, gamma, window-geometry or idle writes.
 */
#include <picom/api.h>
#include <picom/backend.h>
#include <fcntl.h>
#include <inttypes.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

static bool (*copy_original)(backend_t *, ivec2, image_handle, image_handle, const region_t *);
static bool (*present_original)(backend_t *);
static uint64_t serial, acknowledged;
static int dx, dy;

static void read_offset(void) {
    serial = 0; dx = dy = 0;
    const char *path = getenv("BP_OLED_OFFSET_FILE");
    int fd = path ? open(path, O_RDONLY | O_NOFOLLOW | O_CLOEXEC) : -1;
    if (fd < 0) return;
    struct stat st;
    if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_uid != getuid()
            || (st.st_mode & 077) || st.st_size > 80) { close(fd); return; }
    FILE *f = fdopen(fd, "r");
    if (!f) { close(fd); return; }
    char extra;
    if (fscanf(f, "%"SCNu64" %d %d %c", &serial, &dx, &dy, &extra) != 3
            || dx < -1 || dx > 1 || dy < -1 || dy > 1) serial = 0, dx = dy = 0;
    fclose(f);
}

static bool shifted_copy(backend_t *base, ivec2 origin, image_handle target,
                         image_handle source, const region_t *region) {
    if (target != base->ops.back_buffer(base))
        return copy_original(base, origin, target, source, region);
    read_offset();
    /* Full-damage rendering keeps the unshifted composition cache intact.
     * Vsync presents the completed image; the one-pixel uncovered edge is black.
     */
    if (!base->ops.clear(base, target, (struct color){0, 0, 0, 1})) return false;
    origin.x += dx; origin.y += dy;
    return copy_original(base, origin, target, source, region);
}

static void acknowledge(void) {
    const char *path = getenv("BP_OLED_ACK_FILE");
    if (!path || !serial || serial == acknowledged) return;
    char temporary[PATH_MAX];
    if (snprintf(temporary, sizeof(temporary), "%s.XXXXXX", path) >= (int)sizeof(temporary)) return;
    int fd = mkstemp(temporary);
    if (fd < 0) return;
    FILE *f = fdopen(fd, "w");
    if (!f) { close(fd); unlink(temporary); return; }
    fprintf(f, "{\"pid\":%ld,\"serial\":%"PRIu64",\"offset\":[%d,%d]}\n",
            (long)getpid(), serial, dx, dy);
    int failed = fclose(f);
    if (!failed && !rename(temporary, path)) {
        acknowledged = serial;
        fprintf(stderr, "OLED_RENDER_OFFSET=%d,%d\n", dx, dy);
    }
    unlink(temporary);
}

static bool shifted_present(backend_t *base) {
    bool ok = present_original(base);
    if (ok) acknowledge();
    return ok;
}

static void entry(backend_t *base, void *data) {
    (void)data;
    copy_original = base->ops.copy_area_quantize;
    present_original = base->ops.present;
    if (!copy_original || !present_original || !base->ops.clear) exit(1);
    serial = acknowledged = 0;
    base->ops.copy_area_quantize = shifted_copy;
    base->ops.present = shifted_present;
    fprintf(stderr, "OLED_RENDER_BACKEND=XRENDER; PID=%ld\n", (long)getpid());
}

__attribute__((constructor)) static void register_plugin(void) {
    const struct picom_api *api = picom_api_get_interfaces(PICOM_API_MAJOR, PICOM_API_MINOR, "blueprint-oled");
    if (!api || !api->add_backend_plugin("xrender", PICOM_BACKEND_MAJOR, PICOM_BACKEND_MINOR, entry, NULL)) {
        fprintf(stderr, "OLED_RENDER_API=UNAVAILABLE\n");
        exit(1);
    }
}
