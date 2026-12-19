#include <assert.h>
#include <stdint.h>
#include <string.h>
typedef struct Context Context;
typedef uint32_t (*Code)(Context *);
typedef struct { Code (*lookup)(Context *, uint32_t); } Host;
struct Context {
    uint64_t now;
    uint32_t epoch, tls, r[16], *vfp, *fpscr, exit, budget, exclusive;
    uint8_t **write_pages;
    Host *host;
};
static float vfp_from_s(uint32_t word) {
    float result;
    memcpy(&result, &word, 4);
    return result;
}
enum { camera = 0x08100000, actor = 0x08101000, target = 0x08102000, model = 0x08103000 };
static uint32_t mem_read32(Context *ctx, uint32_t address) {
    switch (address) {
        case 0x01F00118: return (uint32_t)ctx->now;
        case 0x01F0011C: return ctx->now >> 32;
        case 0x01F00120: return ctx->epoch;
        case 0x01F00114: return 0x58594454;
        case model: return 0x510000;
        case 0x510008: return 0x0037C014;
        case model + 0x93c: return actor;
        case model + 0x6c: return target;
        case camera + 0x64: return target;
        case actor + 0x178: return 3;
        case actor + 0x168: return model;
        case actor + 0x24: return 0x3f800000;
        default: assert(address >= camera); return 0;
    }
}
#include "../src/native/motion.h"

#define VICTOR_VISUAL_IMPL
#include "../src/native/visual.h"

static unsigned views, matrices;
static uint32_t sample(Context *ctx) {
    assert(victor_sampling());
    if (ctx->r[15] == 0x003609A8) {
        assert(ctx->r[0] == target && ctx->r[1] == 1);
        ++matrices;
    } else {
        assert(ctx->r[15] == 0x6ca754 && ctx->r[0] == camera && ctx->vfp[0] == 0x3D088889);
        ++views;
    }
    ctx->r[0] = 1;
    *ctx->fpscr = 42;
    return ctx->r[14];
}
static Code lookup(Context *ctx, uint32_t pc) { return sample; }

static void test_visual(void) {
    static uint8_t *pages[65536];
    uint8_t mapped;
    for (unsigned i = 0; i < 65536; ++i) pages[i] = &mapped;
    Host host = {lookup};
    uint32_t status = 0;
    Context ctx = {.epoch = 0xD7000001, .host = &host, .write_pages = pages, .fpscr = &status};
    for (unsigned hz = 30; hz <= 120; hz *= 2) {
        views = matrices = 0;
        for (unsigned i = 0; i < hz; ++i) {
            ctx.now = 268111856ull * i / hz;
            if (!(i % (hz / 30))) {
                victor_begin(&ctx);
                victor_camera(&ctx, 0x6ca754, camera, target, target, target);
                victor_view(&ctx, target);
            }
            victor_render(&ctx, 0x0ffff000);
            victor_render(&ctx, 0x0ffff000);
        }
        assert(views == hz - 30 && matrices == views);
        assert(!ctx.r[0] && !status && !victor_sampling());
        victor_begin(&ctx);
        // No field camera was captured in a scripted scene.
        ctx.now += 4000000;
        victor_render(&ctx, 0x0ffff000);
        assert(views == hz - 30 && matrices == views);
        victor_begin(&ctx);
        victor_camera(&ctx, 0x6ca754, camera, target, target, target);
        victor_view(&ctx, target);
        ++ctx.epoch;
        ctx.now += 4000000;
        victor_render(&ctx, 0x0ffff000);
        assert(views == hz - 30 && matrices == views);
    }
}

int main(void) {
    test_visual();
    const uint64_t hz = 268111856;
    Context ctx = {0, 0};
    assert(victor_motion(&ctx, 1) == 1);
    ctx.epoch = 0xD7000001;
    for (unsigned fps = 30; fps <= 120; fps += 30) {
        ++ctx.epoch;
        ctx.now = 0;
        assert(victor_motion(&ctx, 1) == 1);
        assert(victor_motion(&ctx, 2) == 1);
        double total = 0, alternate = 0;
        for (unsigned frame = 1; frame <= fps; ++frame) {
            ctx.now = hz * frame / fps;
            total += victor_motion(&ctx, 1);
            assert(victor_motion(&ctx, 1) == 0);
            if (!(frame % 2)) alternate += victor_motion(&ctx, 2);
        }
        assert(total > 29.999 && total < 30.001);
        assert(alternate > 29.999 && alternate < 30.001);
    }
    ctx.now += hz * 30;
    assert(victor_motion(&ctx, 1) == 1);
    ctx.now -= hz;
    assert(victor_motion(&ctx, 1) == 1);
    ++ctx.epoch;
    assert(victor_motion(&ctx, 1) == 1);
    ctx.now += hz / 13;
    assert(victor_motion(&ctx, 1) == 2);
    return 0;
}
