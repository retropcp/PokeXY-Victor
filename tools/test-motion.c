#include <assert.h>
#include <math.h>
#include <stdint.h>
#include <string.h>

typedef struct {
    uint32_t tls, epoch, mask, hz;
    uint64_t now;
    uint8_t mem[256];
    int split;
} Context;

static uint32_t mem_read32(Context *ctx, uint32_t address) {
    switch (address) {
        case 0x01F00118: return (uint32_t)ctx->now;
        case 0x01F0011C: return ctx->now >> 32;
        case 0x01F00120: return ctx->epoch;
        case 0x01F00114: return 0x58594454;
        case 0x01F0010C: return ctx->hz;
        case 0x01F00110: return ctx->mask;
        default: {
            uint32_t word;
            assert(address <= sizeof(ctx->mem)-4);
            memcpy(&word, ctx->mem+address, 4);
            return word;
        }
    }
}
static void mem_write32(Context *ctx, uint32_t address, uint32_t word) {
    assert(address <= sizeof(ctx->mem)-4);
    memcpy(ctx->mem+address, &word, 4);
}
static uint8_t *mem_write_span(Context *ctx, uint32_t address, unsigned size) {
    assert(address <= sizeof(ctx->mem)-size);
    return ctx->split ? NULL : ctx->mem+address;
}
static const uint8_t *mem_read_span(Context *ctx, uint32_t address, unsigned size) {
    return mem_write_span(ctx, address, size);
}

#include "../src/native/visual.h"

static XYTransform pose(float x, float angle) {
    float c = cosf(angle), s = sinf(angle);
    return (XYTransform){{c,0,s,x, 0,1,0,0, -s,0,c,0}};
}
static void tick(Context *ctx, unsigned i) {
    ctx->now = 268111856ull * i / 60;
    ctx->mask = (i & 1) ? 2 : 3;
}

static void test_cadence(void) {
    Context ctx = {.epoch=0xD7000001, .hz=60};
    for (unsigned i=0; i<120; ++i) {
        tick(&ctx,i);
        float x = (float)(i/2)*2;
        XYTransform actor = pose(x,0), view = pose(-x,0);
        for (int pass=0; pass<2; ++pass) {
            const XYTransform *a = xy_sample(&ctx,1,2,1,&actor);
            const XYTransform *v = xy_sample(&ctx,1,0,3,&view);
            assert(!!a == (i>=2 && !(i&1)));
            assert(!!v == !!a);
            float position = a ? a->v[3] : x;
            assert(position == (i ? i-1 : 0));
            assert(position + (v ? v->v[3] : view.v[3]) == 0);
            assert(actor.v[3] == x);
        }
    }
    tick(&ctx,120);
    XYTransform next = pose(120,0);
    assert(!xy_sample(&ctx,1,3,1,&next)); // new owner
    ctx.hz = 30;
    assert(!xy_sample(&ctx,1,2,1,&next));
    ctx.hz = 60;
    ++ctx.epoch;
    assert(!xy_sample(&ctx,1,2,1,&next)); // reload
    tick(&ctx,121);
    assert(!xy_sample(&ctx,1,2,1,&next));
    tick(&ctx,128);
    next.v[3] = 125;
    assert(!xy_sample(&ctx,1,2,1,&next)); // missed draws
    tick(&ctx,129);
    next.v[3] = 126;
    assert(!xy_sample(&ctx,1,2,1,&next));
    tick(&ctx,130);
    next.v[3] = 127;
    assert(!xy_sample(&ctx,1,2,1,&next)); // already animating each frame
}

static void test_rotations(void) {
    XYTransform a = pose(0,0), b = pose(4,1.57079633f), out;
    assert(xy_half_pose(&a,&b,&out) && out.v[3] == 2);
    assert(fabsf(out.v[0]-.70710678f)<.00001f && fabsf(out.v[2]-.70710678f)<.00001f);
    a = pose(0,3.13f);
    b = pose(0,-3.13f);
    assert(xy_half_pose(&a,&b,&out) && fabsf(out.v[0]+1)<.00001f);
    a = pose(0,0);
    b = pose(100,0);
    assert(!xy_half_pose(&a,&b,&out)); // cut
    b = pose(0,0);
    b.v[5] = 1.5f;
    assert(xy_half_pose(&a,&b,&out) && out.v[5] == 1.25f);
    b.v[5] = -1;
    assert(!xy_half_pose(&a,&b,&out));
    b.v[5] = 0;
    assert(!xy_half_pose(&a,&b,&out));
    b.v[5] = 1;
    b.v[1] = .5f;
    assert(!xy_half_pose(&a,&b,&out));
    b = pose(NAN,0);
    assert(!xy_half_pose(&a,&b,&out));
}

static void test_scratch(int split) {
    Context ctx = {.epoch=0xD7000010u+split, .hz=60, .split=split};
    for (unsigned i=0; i<4; ++i) {
        tick(&ctx,i);
        XYTransform joint = pose(i<2 ? 2 : 6,0), result;
        memcpy(ctx.mem+32,&joint,48);
        uint32_t addr = xy_joint(&ctx,32,0x4200,1,128);
        assert(addr == (i==2 ? 128 : 32));
        memcpy(&result,ctx.mem+addr,48);
        assert(result.v[3] == (i==2 ? 4 : joint.v[3]));
        assert(!memcmp(ctx.mem+32,&joint,48));
    }
}
int main(void) {
    test_cadence();
    test_rotations();
    test_scratch(0);
    test_scratch(1);
    return 0;
}
