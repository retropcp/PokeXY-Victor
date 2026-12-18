#include <assert.h>
#include <stdint.h>
typedef struct { uint64_t now; uint32_t epoch; } Context;
static uint32_t mem_read32(Context *ctx, uint32_t address) {
    switch (address) {
        case 0x01F00118: return (uint32_t)ctx->now;
        case 0x01F0011C: return ctx->now >> 32;
        case 0x01F00120: return ctx->epoch;
        default: assert(0); return 0;
    }
}
#include "../src/native/motion.h"

int main(void) {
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
