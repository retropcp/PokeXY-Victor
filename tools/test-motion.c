#include <assert.h>
#include <math.h>
#include <stdint.h>
#include <string.h>

typedef struct Context Context;
typedef uint32_t (*Code)(Context *);
typedef struct { Code (*lookup)(Context *, uint32_t); } TestHost;

struct Context {
    TestHost *host;
    uint32_t r[16], *vfp, *fpscr, budget, exclusive, exit;
    uint8_t **read_pages, **write_pages;
    uint32_t tls, epoch, mask, hz;
    uint64_t now;
    uint8_t mem[0x3000];
    int split;
};

static uint32_t mem_read32(Context *ctx, uint32_t address) {
    if (address == 0x00100038) return 0x003095F4;
    if (address == 0x00200018) return 0x00400100;
    if (address >= 0x08000000) address -= 0x08000000;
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
    if (address >= 0x08000000) address -= 0x08000000;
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
            assert(fabsf(position - (i ? i-1 : 0)) < .00001f);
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
    assert(xy_blend(&a,&b,.5f,&out) && out.v[3] == 2);
    assert(fabsf(out.v[0]-.70710678f)<.00001f && fabsf(out.v[2]-.70710678f)<.00001f);
    a = pose(0,3.13f);
    b = pose(0,-3.13f);
    assert(xy_blend(&a,&b,.5f,&out) && fabsf(out.v[0]+1)<.00001f);
    a = pose(0,0);
    b = pose(100,0);
    assert(!xy_blend(&a,&b,.5f,&out)); // cut
    b = pose(0,0);
    b.v[5] = 1.5f;
    assert(xy_blend(&a,&b,.5f,&out) && out.v[5] == 1.25f);
    b.v[5] = -1;
    assert(!xy_blend(&a,&b,.5f,&out));
    b.v[5] = 0;
    assert(!xy_blend(&a,&b,.5f,&out));
    b.v[5] = 1;
    b.v[1] = .5f;
    assert(!xy_blend(&a,&b,.5f,&out));
    b = pose(NAN,0);
    assert(!xy_blend(&a,&b,.5f,&out));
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
        assert(fabsf(result.v[3] - (i==2 ? 4 : joint.v[3])) < .00001f);
        assert(!memcmp(ctx.mem+32,&joint,48));
    }
}
static void test_delayed_submission(void) {
    Context ctx = {.epoch=0xD7000020, .hz=60};
    XYTransform a = pose(0,0), b = pose(10,0);
    tick(&ctx,1);
    assert(!xy_sample(&ctx,1,2,1,&a));
    ctx.now += 4000000;
    ctx.mask = 3;
    assert(!xy_sample(&ctx,1,2,1,&a));
    ctx.now += 5000000;
    ctx.mask = 2;
    const XYTransform *sample = xy_sample(&ctx,1,2,1,&b);
    assert(sample && fabsf(sample->v[3]-40.f/9.f)<.00001f);
    ctx.now += 4500000;
    assert(!xy_sample(&ctx,1,2,1,&b));
}

#include "../src/native/motion.h"

static float vfp_from_s(uint32_t word) {
    float value;
    memcpy(&value, &word, sizeof(value));
    return value;
}
static uint32_t vfp_to_s(Context *ctx, float value) {
    (void)ctx;
    uint32_t word;
    memcpy(&word, &value, sizeof(word));
    return word;
}

static unsigned demo_base;
static uint32_t field_base;
#define VICTOR_FIELD_DEMO demo_base
#define VICTOR_FIELD field_base
#define VICTOR_VISUAL_IMPL
#include "../src/native/scene.h"
#define RECOMP_EXPORT
#include "../src/native/frame_trace.h"

static void test_scene(void) {
    static uint8_t *pages[0x8002];
    Context ctx = {.epoch=0xD7000020, .hz=60, .write_pages=pages};
    const uint32_t dst=0x08000000, src=0x08001000;
    pages[dst >> 12] = pages[src >> 12] = ctx.mem;
    tick(&ctx, 2);
    victor_begin(&ctx);
    victor_bind(&ctx, dst, src);
    assert(victor_draw_view(&ctx, dst) == dst);
    tick(&ctx, 3);
    visual.last = victor_now(&ctx);
    visual.published = 1;
    assert(victor_draw_view(&ctx, dst) == src);
    ++ctx.tls;
    assert(victor_draw_view(&ctx, dst) == dst);
    --ctx.tls;
    visual.sampling = 2;
    victor_eye_node(src);
    assert(victor_use_eye(&ctx, src) && !victor_use_eye(&ctx, dst));
    visual.sampling = 0;
    assert(!victor_use_eye(&ctx, src));
    visual.camera.owner = src;
    visual.output = dst;
    victor_override(&ctx, src);
    assert(visual.camera.owner);
    victor_override(&ctx, dst);
    assert(!visual.camera.owner);
    ++ctx.epoch;
    assert(victor_draw_view(&ctx, dst) == dst);
    tick(&ctx, 4);
    victor_begin(&ctx);
    assert(victor_draw_view(&ctx, dst) == dst);
    ctx.hz = 30;
    victor_begin(&ctx);
    assert(!victor_active(&ctx));
}

static void test_follow_pose(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000030, .hz=60, .write_pages=pages};
    const uint32_t owner = 0x08000000, pose = 128;
    pages[owner >> 12] = ctx.mem;
    tick(&ctx, 2);
    victor_begin(&ctx);
    tick(&ctx, 3);
    visual.last = victor_now(&ctx);
    visual.camera.owner = owner;
    visual.view = visual.output = owner + 0x200;
    visual.target = owner + 0x400;
    mem_write32(&ctx, owner + 0x64, visual.target);
    const uint32_t actor = owner+0x500, route = owner+0x600;
    mem_write32(&ctx, route+0x900, 1);
    mem_write32(&ctx, route+0x904, (3u << 16) | 6);
    mem_write32(&ctx, route+0x914, vfp_to_s(&ctx, 117));
    mem_write32(&ctx, route+0xc0, vfp_to_s(&ctx, 5));
    uint32_t word = vfp_to_s(&ctx, 108);
    mem_write32(&ctx, owner+0x6c, word);
    mem_write32(&ctx, route+0x114, word);
    mem_write32(&ctx, actor+0x154, word);
    mem_write32(&ctx, pose, word);
    victor_walk(&ctx, route, actor);
    victor_walk(&ctx, route, actor+0x200);
    victor_walk(&ctx, route, actor);
    assert(visual.walk_count == 2);
    victor_actor_position(&ctx, actor+4, pose);
    assert(mem_read32(&ctx, pose) == word);
    victor_actor_position(&ctx, actor, pose);
    assert(vfp_from_s(mem_read32(&ctx, pose)) == 109.5f);
    victor_solve(&ctx, owner, 1);
    assert(mem_read32(&ctx, owner+0x6c) == mem_read32(&ctx, pose));
    victor_solve(&ctx, owner, 0);
    assert(mem_read32(&ctx, owner+0x6c) == word);
    assert(mem_read32(&ctx, actor+0x154) == word);
    mem_write32(&ctx, pose, word);
    visual.sampling = 1;
    victor_actor_position(&ctx, actor, pose);
    assert(mem_read32(&ctx, pose) == word);
    visual.sampling = 0;
    mem_write32(&ctx, route+0x900, 0);
    victor_actor_position(&ctx, actor, pose);
    assert(mem_read32(&ctx, pose) == word);
    mem_write32(&ctx, route+0x900, 2);
    mem_write32(&ctx, route+0x904, (6u << 16) | 6);
    word = vfp_to_s(&ctx, 99);
    mem_write32(&ctx, route+0x114, word);
    mem_write32(&ctx, actor+0x154, word);
    mem_write32(&ctx, pose, word);
    victor_actor_position(&ctx, actor, pose);
    assert(vfp_from_s(mem_read32(&ctx, pose)) == 100.5f);
    tick(&ctx, 4);
    victor_begin(&ctx);
    victor_walk(&ctx, route, actor);
    mem_write32(&ctx, pose, word);
    victor_actor_position(&ctx, actor, pose);
    assert(mem_read32(&ctx, pose) == word);
}

static void test_script_camera(void) {
    assert(victor_script_moving(60u<<16, 0, (59u<<16)|1));
    assert(!victor_script_moving(60u<<16, 0, (60u<<16)|1));
    assert(victor_script_moving(40, 1u<<16, 0));
    assert(victor_script_moving(0, 0, 2u<<16));
    assert(!victor_script_moving(0, 0, 1u<<16));
    assert(!victor_script_moving(0, 0, 0));
    Context ctx = {.epoch=0xD7000035, .hz=60};
    tick(&ctx, 2);
    victor_begin(&ctx);
    visual.output = 128;
    visual.script.pending = 256;
    visual.script.distance = 1;
    visual.script.fov = 2;
    visual.script.matrix[11] = 3;
    mem_write32(&ctx, 256+0xdc, 4);
    mem_write32(&ctx, 256+0x80, 5);
    mem_write32(&ctx, 256+0xb4, 6);
    victor_script_commit(&ctx, 132, 256);
    assert(!visual.script.active && visual.script.pending == 256);
    victor_script_commit(&ctx, 128, 256);
    assert(visual.script.active == 128 && !visual.script.pending);
    assert(mem_read32(&ctx, 256+0xdc) == 1 && visual.script.distance == 4);
    assert(mem_read32(&ctx, 256+0x80) == 2 && visual.script.fov == 5);
    assert(mem_read32(&ctx, 256+0xb4) == 3 && visual.script.matrix[11] == 6);
    victor_begin(&ctx);
    assert(!visual.script.active);
}

static void test_lens_binding(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.write_pages=pages};
    const uint32_t lens=0x08000000, slots=lens+0x100, slot=slots+0x40;
    const uint32_t group=slot+0x40, binding=group+0x40, child=binding+0x40, clock=child+0x80;
    pages[lens >> 12] = ctx.mem;
    mem_write32(&ctx, lens+0x8c, slots);
    mem_write32(&ctx, slots+8, 1);
    mem_write32(&ctx, slots+12, slot);
    mem_write32(&ctx, slot+4, 1u<<16);
    mem_write32(&ctx, slot+16, group);
    mem_write32(&ctx, group, 0x0059B128);
    mem_write32(&ctx, group+0x24, 1);
    mem_write32(&ctx, group+0x28, binding);
    mem_write32(&ctx, binding+8, child);
    mem_write32(&ctx, child, 0x0059B7DC);
    mem_write32(&ctx, child+0x1c, 2u<<8);
    mem_write32(&ctx, child+0x30, clock);
    assert(victor_lens_clock(&ctx, lens) == clock);
    mem_write32(&ctx, child+0x1c, 1u<<8);
    assert(!victor_lens_clock(&ctx, lens));
    mem_write32(&ctx, child+0x1c, 2u<<8);
    mem_write32(&ctx, group+0x24, 2);
    assert(!victor_lens_clock(&ctx, lens));
}

static void test_player_shadow(uint32_t rig) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000051, .hz=60, .write_pages=pages};
    const uint32_t actor=0x08000000, joints=actor+0x300, node=actor+0xe00;
    const uint32_t link=actor+0x200, matrix=actor+0x220, stride=0x120;
    const uint32_t left=joints+5*stride, right=joints+9*stride;
    pages[actor >> 12] = ctx.mem;
    tick(&ctx, 2);
    victor_begin(&ctx);
    mem_write32(&ctx, actor+0x44, joints);
    mem_write32(&ctx, actor+0x4c, 0x50228);
    mem_write32(&ctx, actor+0x50, stride);
    mem_write32(&ctx, actor+0x144, 0x400);
    assert(!victor_foot_joint(&ctx, actor, left));
    mem_write32(&ctx, actor+0x4c, rig);
    assert(victor_foot_joint(&ctx, actor, left));
    assert(victor_foot_joint(&ctx, actor, right));
    assert(!victor_foot_joint(&ctx, actor, left+4));
    assert(!victor_foot_joint(&ctx, actor, left+stride));
    assert(!victor_walker(&ctx, actor));
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, right);
    mem_write32(&ctx, right+0x34, vfp_to_s(&ctx, 1.f));
    mem_write32(&ctx, matrix+8, vfp_to_s(&ctx, 0.75f));
    mem_write32(&ctx, matrix+32, vfp_to_s(&ctx, -0.75f));
    mem_write32(&ctx, matrix+28, 42);
    victor_shadow(&ctx, link, right, actor);
    victor_rigid(&ctx, node+0x38, matrix);
    assert(vfp_from_s(mem_read32(&ctx, matrix)) == 0.75f);
    tick(&ctx, 3);
    visual.last = ctx.now;
    victor_shadow_pose(&ctx, actor);
    mem_write32(&ctx, right+0x34, 0);
    mem_write32(&ctx, right+0x54, vfp_to_s(&ctx,-1.f));
    victor_rigid(&ctx, node+0x38, matrix);
    assert(vfp_from_s(mem_read32(&ctx, matrix+8)) == 0.75f);
    assert(vfp_from_s(mem_read32(&ctx, matrix+32)) == -0.75f);
    assert(mem_read32(&ctx, matrix+28) == 42);
    mem_write32(&ctx, actor+0x144, 0);
    assert(!victor_foot_joint(&ctx, actor, right));
}

static void test_hair_pose(void) {
    static uint8_t *pages[0x8003];
    Context ctx = {.epoch=0xD7000052, .hz=60, .write_pages=pages};
    const uint32_t actor=0x08000000, child=actor+0x200, root=actor+0x400;
    const uint32_t bones=actor+0x2100, head=bones+0x120, tip=bones+8*0x120;
    for (unsigned i=0; i<3; ++i) pages[(actor>>12)+i] = ctx.mem+i*4096;
    tick(&ctx, 2);
    victor_begin(&ctx);
    mem_write32(&ctx, actor+0x44, root);
    mem_write32(&ctx, actor+0x4c, 0x50229);
    mem_write32(&ctx, actor+0xe4, child);
    mem_write32(&ctx, actor+0x144, 0x400);
    mem_write32(&ctx, actor+0x148, 1);
    mem_write32(&ctx, child+0x44, bones);
    mem_write32(&ctx, child+0x4c, 0x20009);
    mem_write32(&ctx, child+0x50, 0x1c0120);
    mem_write32(&ctx, child+0x5c, 4);
    mem_write32(&ctx, child+0xc0, actor);
    mem_write32(&ctx, child+0xc8, 1);
    mem_write32(&ctx, bones+0xb4, root+24*0x120);
    // A small scale change during a turn must not discard the spring pose.
    XYTransform before=pose(3,0), after=pose(8,1.57079633f), strand=pose(4.996f,0);
    before.v[0] = strand.v[0] = 0.998f;
    memcpy(ctx.mem+(head-actor)+0xc8, &before, 48);
    memcpy(ctx.mem+(head-actor)+0x30, &after, 48);
    memcpy(ctx.mem+(tip-actor)+0xc8, &strand, 48);
    victor_hair_pose(&ctx, child);
    assert(!mem_read32(&ctx, tip+0x3c));
    visual.sampling=1;
    mem_write32(&ctx, actor+0xe4, 0);
    victor_hair_pose(&ctx, child);
    assert(!mem_read32(&ctx, tip+0x3c));
    mem_write32(&ctx, actor+0xe4, child);
    mem_write32(&ctx, head+0xc8, 0);
    victor_hair_pose(&ctx, child);
    assert(!mem_read32(&ctx, tip+0x3c));
    mem_write32(&ctx, head+0xc8, vfp_to_s(&ctx, before.v[0]));
    victor_hair_pose(&ctx, child);
    assert(fabsf(vfp_from_s(mem_read32(&ctx, tip+0x3c))-8.f)<0.0001f);
    assert(fabsf(vfp_from_s(mem_read32(&ctx, tip+0x5c))+2.f)<0.0001f);
    assert(fabsf(vfp_from_s(mem_read32(&ctx, tip+0x38))-1.f)<0.0001f);
    assert(!memcmp(ctx.mem+(head-actor)+0x30, &after, 48));
    assert(!memcmp(ctx.mem+(tip-actor)+0xc8, &strand, 48));
    mem_write32(&ctx, tip+0x3c, 0);
    // Saving at f_003A7768 entry must restore clobbered +c8 and transform from +30.
    XYTransform prior30=pose(4,0), tip30=pose(6.5f,0);
    memcpy(ctx.mem+(head-actor)+0x30, &prior30, 48);
    memcpy(ctx.mem+(tip-actor)+0x30, &tip30, 48);
    victor_hair_save(&ctx, child);
    memcpy(ctx.mem+(head-actor)+0xc8, &after, 48);
    memcpy(ctx.mem+(tip-actor)+0xc8, &after, 48);
    memcpy(ctx.mem+(head-actor)+0x30, &after, 48);
    victor_hair_pose(&ctx, child);
    assert(!memcmp(ctx.mem+(head-actor)+0xc8, &before, 48));
    assert(!memcmp(ctx.mem+(tip-actor)+0xc8, &strand, 48));
    assert(fabsf(vfp_from_s(mem_read32(&ctx, tip+0x3c))-8.f)<0.0001f);
    assert(fabsf(vfp_from_s(mem_read32(&ctx, tip+0x5c))+2.5f)<0.0001f);
    visual.sampling=0;
}

static uint32_t wrap_calls, wrap_arg, wrap_actor;
static uint32_t record_wrap_cb(Context *ctx) {
    ++wrap_calls;
    wrap_actor = ctx->r[0];
    wrap_arg = ctx->r[1];
    mem_write32(ctx, ctx->r[0] + 0x18, 0);
    return ctx->r[14];
}
static Code wrap_lookup(Context *ctx, uint32_t entry) {
    (void)ctx;
    return entry == 0x00400100u ? record_wrap_cb : 0;
}
static void test_loop_wrap_defer(void) {
    static uint8_t *pages[0x8003], *rpages[0x8001];
    TestHost host = {wrap_lookup};
    uint32_t status = 0;
    Context ctx = {.host=&host, .fpscr=&status, .epoch=0xD7000053, .hz=60,
                   .read_pages=rpages, .write_pages=pages};
    const uint32_t actor=0x08000000, vt=0x00200000;
    pages[actor >> 12] = ctx.mem;
    pages[(actor >> 12) + 1] = ctx.mem + 0x1000;
    pages[(actor >> 12) + 2] = ctx.mem + 0x2000;
    rpages[vt >> 12] = ctx.mem + 0x2000;
    mem_write32(&ctx, actor, vt);
    mem_write32(&ctx, actor + 0x4e, 3);
    mem_write32(&ctx, actor + 0x20, vfp_to_s(&ctx, 14.f));
    mem_write32(&ctx, actor + 0x144, 0x400);
    // Write vt[+0x18] directly inside backing memory for read_pages check.
    uint32_t cb = 0x00400100u;
    memcpy(ctx.mem + 0x2018, &cb, 4);
    tick(&ctx, 2);
    victor_begin(&ctx);
    visual.sampling = 1;
    // One-shot clip (0x20) and length-1 hold clip must never be deferred.
    mem_write32(&ctx, actor + 0x144, 0x420);
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(!visual.wrap_count);
    mem_write32(&ctx, actor + 0x144, 0x400);
    mem_write32(&ctx, actor + 0x20, vfp_to_s(&ctx, 1.f));
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 0.5f), vfp_to_s(&ctx, 0.5f));
    assert(!visual.wrap_count);
    mem_write32(&ctx, actor + 0x20, vfp_to_s(&ctx, 14.f));
    // Non-0034EE7C callers (e.g. battle 0042BD48, 004494A0) must never defer wrap.
    victor_wrap_caller(&ctx, actor, 0x0042BD48u);
    victor_wrap_caller(&ctx, actor, 0x004494A0u);
    visual.sampling = 1;
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(!visual.wrap_count);
    visual.sampling = 0;
    // Record f_0034EDD8 (0034EE7C) as the actor's logic caller.
    victor_wrap_caller(&ctx, actor, 0x0034EE7Cu);
    visual.sampling = 1;
    // One-shot clip (0x20) and length-1 hold clip must never be deferred.
    mem_write32(&ctx, actor + 0x144, 0x420);
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(!visual.wrap_count);
    mem_write32(&ctx, actor + 0x144, 0x400);
    mem_write32(&ctx, actor + 0x20, vfp_to_s(&ctx, 1.f));
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 0.5f), vfp_to_s(&ctx, 0.5f));
    assert(!visual.wrap_count);
    mem_write32(&ctx, actor + 0x20, vfp_to_s(&ctx, 14.f));
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(visual.wrap_count == 1);
    visual.sampling = 0;
    // If the actor's caller is no longer 0034EE7C on the next logic tick, drop it.
    tick(&ctx, 4);
    victor_begin(&ctx);
    mem_write32(&ctx, actor + 0x18, vfp_to_s(&ctx, 14.f));
    wrap_calls = 0;
    wrap_actor = 0;
    wrap_arg = 0;
    victor_wrap_caller(&ctx, actor, 0x0042BD48u);
    victor_wrap_before_advance(&ctx, actor, 0x08002800u);
    assert(wrap_calls == 0 && !visual.wrap_count);
    // With 0034EE7C still calling on the next logic tick, invoke vt[+0x18].
    visual.sampling = 1;
    victor_wrap_caller(&ctx, actor, 0x0034EE7Cu);
    visual.sampling = 0;
    victor_wrap_caller(&ctx, actor, 0x0034EE7Cu);
    visual.sampling = 1;
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(visual.wrap_count == 1);
    visual.sampling = 0;
    tick(&ctx, 6);
    victor_begin(&ctx);
    victor_wrap_caller(&ctx, actor, 0x0034EE7Cu);
    victor_wrap_before_advance(&ctx, actor, 0x08002800u);
    assert(wrap_calls == 1 && wrap_actor == actor && wrap_arg == 3);
    assert(!visual.wrap_count);
    // DllField+0x7BB80 wraps only when field_seen is set (never in battle).
    tick(&ctx, 8);
    victor_begin(&ctx);
    field_base = 0x006A9000u;
    visual.field_seen = 0;
    victor_wrap_caller(&ctx, actor, 0x006A9000u + 0x7BB80u);
    visual.sampling = 1;
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(!visual.wrap_count);
    visual.sampling = 0;
    visual.field_seen = 1;
    victor_wrap_caller(&ctx, actor, 0x006A9000u + 0x7BB80u);
    visual.sampling = 1;
    victor_note_wrap(&ctx, actor, vfp_to_s(&ctx, 13.5f), vfp_to_s(&ctx, 0.5f));
    assert(visual.wrap_count == 1);
    visual.sampling = 0;
    tick(&ctx, 10);
    victor_begin(&ctx);
    victor_wrap_caller(&ctx, actor, 0x006A9000u + 0x7BB80u);
    wrap_calls = 0;
    victor_wrap_before_advance(&ctx, actor, 0x08002800u);
    assert(wrap_calls == 1 && !visual.wrap_count);
    field_base = 0;
}

static void test_shadow_draw(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000050, .hz=60, .write_pages=pages};
    uint32_t actor=0x08000000, joint=actor+0x300, node=actor+0x600;
    uint32_t link=actor+0x800, matrix=actor+0x900;
    pages[actor >> 12] = ctx.mem;
    tick(&ctx, 2);
    victor_begin(&ctx);
    mem_write32(&ctx, actor+0x44, joint);
    mem_write32(&ctx, actor+0x4c, 1);
    mem_write32(&ctx, actor+0x50, 0x120);
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, joint);
    mem_write32(&ctx, joint+0x3c, 101);
    mem_write32(&ctx, joint+0x4c, 102);
    mem_write32(&ctx, joint+0x5c, 103);
    mem_write32(&ctx, matrix+28, 42);
    victor_shadow(&ctx, link, joint, actor);
    victor_shadow_pose(&ctx, actor);
    victor_rigid(&ctx, node+0x38, matrix);
    assert(mem_read32(&ctx, matrix+12) == 0);
    tick(&ctx, 3);
    visual.last = victor_now(&ctx);
    victor_rigid(&ctx, node+0x38, matrix);
    assert(mem_read32(&ctx, matrix+12) == 101);
    assert(mem_read32(&ctx, matrix+28) == 42);
    assert(mem_read32(&ctx, matrix+44) == 103);
    // An idle NPC still has a foot shadow after its clip has ended.
    visual.last = visual.start;
    tick(&ctx, 2);
    mem_write32(&ctx, actor+0x4c, 0x4021c);
    mem_write32(&ctx, joint+0x54, vfp_to_s(&ctx,-1.f));
    mem_write32(&ctx, matrix, vfp_to_s(&ctx,0.6f));
    mem_write32(&ctx, matrix+40, vfp_to_s(&ctx,0.6f));
    victor_rigid(&ctx, node+0x38, matrix);
    assert(vfp_from_s(mem_read32(&ctx,matrix+8)) == 0.6f);
    assert(vfp_from_s(mem_read32(&ctx,matrix+32)) == -0.6f);
    assert(mem_read32(&ctx,matrix+28) == 42);
    // D6: on the tick where the clip was seeked (180-degree turn), keep
    // the game's own foot-shadow axis instead of snapping to the new one.
    tick(&ctx, 2);
    victor_begin(&ctx);
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, joint);
    victor_shadow(&ctx, link, joint, actor);
    victor_note_seek(&ctx, actor, vfp_to_s(&ctx, 3.5f));
    victor_note_seek(&ctx, actor, vfp_to_s(&ctx, 8.f));
    assert(visual.seek_count == 1 && visual.seeked[0] == actor);
    mem_write32(&ctx, matrix, vfp_to_s(&ctx,0.6f));
    mem_write32(&ctx, matrix+8, vfp_to_s(&ctx,0.f));
    mem_write32(&ctx, matrix+32, vfp_to_s(&ctx,0.f));
    mem_write32(&ctx, matrix+40, vfp_to_s(&ctx,0.6f));
    victor_rigid(&ctx, node+0x38, matrix);
    assert(vfp_from_s(mem_read32(&ctx,matrix+8)) == 0.f);
    // Next tick the seek mark is gone and the correction applies again.
    tick(&ctx, 4);
    victor_begin(&ctx);
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, joint);
    victor_shadow(&ctx, link, joint, actor);
    assert(!visual.seek_count);
    mem_write32(&ctx, matrix+8, vfp_to_s(&ctx,0.f));
    mem_write32(&ctx, matrix+32, vfp_to_s(&ctx,0.f));
    victor_rigid(&ctx, node+0x38, matrix);
    assert(vfp_from_s(mem_read32(&ctx,matrix+8)) == 0.6f);
    tick(&ctx, 3);
    visual.last = ctx.now;
    mem_write32(&ctx, link+0x14, 0);
    mem_write32(&ctx, joint+0x3c, 99);
    victor_rigid(&ctx, node+0x38, matrix);
    assert(mem_read32(&ctx, matrix+12) == 101);
}

static void test_skin_shadow(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000051, .hz=60, .write_pages=pages};
    uint32_t actor=0x08000000, joint=actor+0x300, node=actor+0x600;
    uint32_t link=actor+0x800, matrix=actor+0xB00;
    pages[actor >> 12] = ctx.mem;
    tick(&ctx, 2);
    victor_begin(&ctx);
    mem_write32(&ctx, actor+0x44, joint);
    mem_write32(&ctx, actor+0x4c, 1);
    mem_write32(&ctx, actor+0x50, 0x120);
    mem_write32(&ctx, node, 0x00100000);
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, joint);
    for (unsigned i = 0; i < 12; ++i) {
        mem_write32(&ctx, joint+0x30+4*i, 200+i);
        mem_write32(&ctx, matrix+4*i, 0x800+i);
    }
    victor_shadow(&ctx, link, joint, actor);
    assert(visual.shadow_count == 1 && visual.shadows[0].foot_actor == actor);
    // A logic-tick draw keeps the game's own shadow palette matrix.
    victor_shadow_pose(&ctx, actor);
    victor_shadow_skin(&ctx, node+0x38, matrix);
    for (unsigned i = 0; i < 12; ++i) assert(mem_read32(&ctx, matrix+4*i) == 0x800+i);
    // An extra draw updates the skinned foot-shadow palette from the live joint.
    tick(&ctx, 3);
    visual.last = victor_now(&ctx);
    victor_shadow_skin(&ctx, node+0x38, matrix);
    for (unsigned i = 0; i < 12; ++i) assert(mem_read32(&ctx, matrix+4*i) == 200+i);
    // Other skinned objects keep their own source matrix.
    for (unsigned i = 0; i < 12; ++i) mem_write32(&ctx, matrix+4*i, 0x900+i);
    victor_shadow_skin(&ctx, node+0x50, matrix);
    for (unsigned i = 0; i < 12; ++i) assert(mem_read32(&ctx, matrix+4*i) == 0x900+i);
    // A shadow whose actor pose has not been resampled stays on the logic pose.
    tick(&ctx, 4);
    victor_begin(&ctx);
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, joint);
    victor_shadow(&ctx, link, joint, actor);
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    for (unsigned i = 0; i < 12; ++i) mem_write32(&ctx, matrix+4*i, 0x900+i);
    victor_shadow_skin(&ctx, node+0x38, matrix);
    for (unsigned i = 0; i < 12; ++i) assert(mem_read32(&ctx, matrix+4*i) == 0x900+i);
    // At 30 Hz both draw paths are disabled.
    ctx.hz = 30;
    tick(&ctx, 6);
    victor_begin(&ctx);
    mem_write32(&ctx, link+8, node);
    mem_write32(&ctx, link+0x14, joint);
    victor_shadow(&ctx, link, joint, actor);
    victor_shadow_pose(&ctx, actor);
    tick(&ctx, 7);
    visual.last = victor_now(&ctx);
    for (unsigned i = 0; i < 12; ++i) mem_write32(&ctx, matrix+4*i, 0x900+i);
    victor_shadow_skin(&ctx, node+0x38, matrix);
    for (unsigned i = 0; i < 12; ++i) assert(mem_read32(&ctx, matrix+4*i) == 0x900+i);
}

static uint32_t scene_calls[4];
static unsigned scene_count;
static uint32_t record_scene_call(Context *ctx) {
    assert(scene_count < 4);
    scene_calls[scene_count++] = ctx->r[15];
    if (ctx->r[15] == 0x00451704)
        assert(vfp_from_s(ctx->vfp[0]) == 131.f);
    if (ctx->r[15] == 0x0037C014)
        assert(victor_graph_mask() == 0x5b);
    if (ctx->r[15] == 0x003095F4) {
        assert(victor_hand_matrix(ctx->r[0], 0) == 0x08000750);
        assert(victor_hand_matrix(ctx->r[0]+4, 42) == 42);
    }
    return ctx->r[14];
}

static Code scene_lookup(Context *ctx, uint32_t entry) {
    (void)ctx;
    (void)entry;
    return record_scene_call;
}

static void test_demo_order(uint32_t publisher, uint32_t actor_slot) {
    static uint8_t *pages[0x8003];
    TestHost host = {scene_lookup};
    uint32_t status = 0;
    Context ctx = {.host=&host, .fpscr=&status, .epoch=0xD7000040, .hz=60, .write_pages=pages};
    const uint32_t graph=0x08000000, lens=graph+0x200, bird=graph+0x400;
    const uint32_t model=graph+0x1000, actor=graph+0x2000;
    pages[graph >> 12] = pages[model >> 12] = pages[actor >> 12] = ctx.mem;
    mem_write32(&ctx, bird+0x178, 1);
    mem_write32(&ctx, bird+0x168, bird+0x200);
    mem_write32(&ctx, model+0x6c, model+0x100);
    mem_write32(&ctx, model+actor_slot, actor);
    scene_count = 0;
    demo_base = 1;
    for (unsigned i = 0; i < 2; ++i) {
        tick(&ctx, 2*i);
        victor_begin(&ctx);
        uint32_t seek = victor_key(&ctx, bird, vfp_to_s(&ctx, 130.f+i), 0x00451704, 0);
        assert(vfp_from_s(seek) == 130.f + 0.5f*i);
        assert(visual.keys[visual.bank][0].frame == 130.f+i);
    }
    visual.graph = graph;
    visual.lens_owner = lens;
    visual.graph_type = visual.lens_type = 0;
    // Reject an unrelated model layout, then record and revalidate the
    // actual binding before allowing the additional pose publication.
    victor_model(&ctx, model, actor, publisher == 0x00465238 ? 0x00468C44 : 0x00465238);
    assert(!visual.models);
    victor_model(&ctx, model, actor, publisher);
    assert(visual.models == 1 && victor_attached(&ctx, visual.bindings[0]));
    mem_write32(&ctx, model+actor_slot, 0);
    assert(!victor_attached(&ctx, visual.bindings[0]));
    mem_write32(&ctx, model+actor_slot, actor);
    visual.sampling = 1;
    assert(victor_sequence(&ctx, 8192));
    assert(scene_count == 4 && scene_calls[0] == 0x00451704 &&
           scene_calls[1] == 0x0037C014 && scene_calls[2] == publisher &&
           scene_calls[3] == 0x003609A8);
    visual.sampling = 0;
    demo_base = 0;
    tick(&ctx, 4);
    victor_begin(&ctx);
    victor_key(&ctx, bird, vfp_to_s(&ctx, 132), 0x00451704, 0);
    assert(victor_graph_mask() == 9 && !visual.used[visual.bank]);

    // In the field, sample the pose first and then publish it through
    // the same model class the normal pass used. Never reuse an old pair.
    mem_write32(&ctx, actor+0x24, vfp_to_s(&ctx, 1));
    victor_model(&ctx, model, actor, publisher);
    victor_track(&ctx, actor, 0x003A91A0);
    assert(visual.count == 1);
    scene_count = 0;
    assert(victor_sample(&ctx, 8192, visual.tracks[0], 0));
    assert(scene_count == 2 && scene_calls[0] == 0x003A8E18 && scene_calls[1] == publisher);
    // A field attachment must belong to the current actor's joint array.
    const uint32_t link=graph+0x600, joint=graph+0x720, node=graph+0xa00;
    mem_write32(&ctx, node, 0x00100000);
    mem_write32(&ctx, link, node);
    mem_write32(&ctx, link+4, joint);
    mem_write32(&ctx, actor+0x44, joint-0x120);
    mem_write32(&ctx, actor+0x4c, 2);
    mem_write32(&ctx, actor+0x50, 0x120);
    victor_hand(&ctx, link, joint+0x30);
    victor_hand(&ctx, link, joint+0x30);
    assert(visual.hand_count == 1);
    scene_count = 0;
    assert(victor_publish_hands(&ctx, 0, actor));
    assert(scene_count == 1 && scene_calls[0] == 0x003095F4);
    assert(victor_hand_matrix(node, 42) == 42);
    mem_write32(&ctx, link+4, 0);
    assert(victor_publish_hands(&ctx, 0, actor) && scene_count == 1);
    mem_write32(&ctx, actor+0x44, 0);
    mem_write32(&ctx, model+0x6c, model+0x200);
    scene_count = 0;
    assert(victor_sample(&ctx, 8192, visual.tracks[0], 0));
    assert(scene_count == 1 && scene_calls[0] == 0x003A8E18);
    // A standalone field NPC supplies its own node in r1.
    mem_write32(&ctx, actor+0x88, node);
    victor_skin(&ctx, actor, node, 0, 0x003A7F50);
    scene_count = 0;
    assert(victor_publish_skin(&ctx, 0, actor));
    assert(scene_count == 1 && scene_calls[0] == 0x003A7F50 && ctx.r[1] == node);
    mem_write32(&ctx, actor+0x44, joint);
    assert(victor_publish_skin(&ctx, 0, actor) && scene_count == 1);
    // D5: with the model detached, sampling falls back to the skin
    // publisher; the RHand node must still evaluate on the extra pass.
    mem_write32(&ctx, link+4, joint);
    victor_skin(&ctx, actor, node, 0, 0x003A7F50);
    visual.count = 0;
    victor_track(&ctx, actor, 0x003A91A0);
    assert(visual.count == 1);
    scene_count = 0;
    assert(victor_sample(&ctx, 8192, visual.tracks[0], 0));
    assert(scene_count == 3 && scene_calls[0] == 0x003A8E18 &&
           scene_calls[1] == 0x003A7F50 && scene_calls[2] == 0x003095F4);
    ctx.hz = 30;
    victor_begin(&ctx);
    victor_model(&ctx, model, actor, publisher);
    assert(!visual.models && !visual.hand_count);
}

static void test_demo_clock(void) {
    static uint8_t *pages[0x8003];
    const uint32_t demo = 0x08000000, seq = demo+0x400;
    Context ctx = {.epoch=0xD7000070, .hz=60, .write_pages=pages};
    pages[demo >> 12] = pages[(demo >> 12)+1] = ctx.mem;
    mem_write32(&ctx, demo+0x14, seq);
    mem_write32(&ctx, demo+0xb0, 1);
    demo_base = 1;
    // The clock can round to the same tick twice, then skip a tick.
    const uint32_t input[] = {0,1,2,3,3,4,6,7,7,7,8,19};
    const uint32_t expected[] = {0,0,1,2,3,4,5,6,7,7,8,19};
    uint32_t last = 0;
    for (unsigned i = 0; i < sizeof(input)/sizeof(input[0]); ++i) {
        tick(&ctx, 2*i);
        victor_begin(&ctx);
        mem_write32(&ctx, seq+0x1828, last);
        mem_write32(&ctx, demo+0xa8, vfp_to_s(&ctx, i ? input[i-1] : 0));
        mem_write32(&ctx, demo+0xa4, vfp_to_s(&ctx, input[i]));
        mem_write32(&ctx, demo+0xac, input[i]);
        uint32_t out = victor_demo_time(&ctx, demo, seq, input[i]);
        assert(out == expected[i] && out >= last && out <= input[i]);
        assert(mem_read32(&ctx, demo+0xac) == input[i]);
        last = out;
    }
    ctx.hz = 30;
    victor_begin(&ctx);
    mem_write32(&ctx, seq+0x1828, 17);
    mem_write32(&ctx, demo+0xa8, vfp_to_s(&ctx, 17));
    assert(victor_demo_time(&ctx, demo, seq, 19) == 19);
    demo_base = 0;
}

static void test_pose_timing(void) {
    Context ctx = {.epoch=0xD7000090, .hz=60};
    tick(&ctx, 2);
    victor_begin(&ctx);
    assert(victor_rate(&ctx, 98, 1) == 0.5f);
    assert(victor_head_step(&ctx, 99) == 0.5f);
    float residual = 1.f - victor_half_gain(0.36f);
    assert(fabsf(residual*residual - 0.64f) < 1e-6f);
    // A delayed secondary draw still consumes only the other half.
    ctx.now += 268111856ull * 51 / 1000;
    visual.last = ctx.now;
    assert(victor_rate(&ctx, 98, 1) == 0.5f);
    assert(victor_rate(&ctx, 98, 1) == 0.f);
    tick(&ctx, 6);
    victor_begin(&ctx);
    assert(victor_rate(&ctx, 98, 1) == 0.5f);
    assert(victor_head_step(&ctx, 99) == 1.f);
    tick(&ctx, 8);
    victor_begin(&ctx);
    assert(victor_rate(&ctx, 98, 1) == 1.f);
    visual.camera.owner = 0x08000000;
    assert(victor_zone(&ctx, 0x080000ac));
    assert(!victor_zone(&ctx, 0x080000b0));
    ctx.hz = 30;
    assert(!victor_zone(&ctx, 0x080000ac));
    assert(victor_rate(&ctx, 98, 1) == 1.f);
}

static void test_timed_turn(void) {
    const uint32_t route = 0x08000000, rotation = 128;
    Context ctx = {.epoch=0xD7000091, .hz=60};
    victor_begin(&ctx);
    VictorWalk walk = {.route=route, .actor=32};
    float step = 0.39269908f;
    mem_write32(&ctx, route+0x904, vfp_to_s(&ctx, 4*step));
    mem_write32(&ctx, route+0x920, 0x401);
    mem_write32(&ctx, route+0x3c, vfp_to_s(&ctx, 1.f));
    mem_write32(&ctx, route+0x1c, vfp_to_s(&ctx, -sinf(step)));
    mem_write32(&ctx, route+0x24, vfp_to_s(&ctx, cosf(step)));
    mem_write32(&ctx, rotation+4, vfp_to_s(&ctx, -step));
    victor_turn(&ctx, &walk, rotation);
    assert(fabsf(vfp_from_s(mem_read32(&ctx, rotation+4)) + 0.5f*step) < 1e-6f);
    mem_write32(&ctx, route+0x920, 0x403);
    victor_turn(&ctx, &walk, rotation);
    visual.walks[visual.bank][0] = walk;
    visual.walk_count = 1;
    tick(&ctx, 2);
    victor_begin(&ctx);
    mem_write32(&ctx, rotation+4, vfp_to_s(&ctx, -3*step));
    victor_turn(&ctx, &walk, rotation);
    assert(vfp_from_s(mem_read32(&ctx, rotation+4)) == -3*step);
    mem_write32(&ctx, route+0x920, 0x404);
    mem_write32(&ctx, route+0x1c, 0);
    mem_write32(&ctx, rotation+4, vfp_to_s(&ctx, -4*step));
    walk.actor++;
    victor_turn(&ctx, &walk, rotation);
    assert(vfp_from_s(mem_read32(&ctx, rotation+4)) == -4*step);
    walk.actor--;
    victor_turn(&ctx, &walk, rotation);
    assert(fabsf(vfp_from_s(mem_read32(&ctx, rotation+4)) + 3.5f*step) < 1e-6f);
}

static void test_patrol_pivot(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000092, .hz=60, .write_pages=pages};
    uint32_t a=0x08000000, r=a+0x400, rot=0x300;
    pages[a>>12]=ctx.mem;
    mem_write32(&ctx,a+0x4c,0x4021c);
    mem_write32(&ctx,a+0x44,a+0x200);
    mem_write32(&ctx,r+0x900,1);
    mem_write32(&ctx,r+0x904,0x10007);
    mem_write32(&ctx,r+0x24,vfp_to_s(&ctx,-1.f));
    VictorWalk w = {.route=r, .actor=a, .timer=0x10007};
    w.pivot = victor_pivot(&ctx,&w);
    assert(fabsf(w.pivot-3.14159265f)<1e-5f);
    for (int i=0; i<6; ++i) {
        w.timer = 0x10007+(i/2)*0x10000;
        mem_write32(&ctx,r+0x904,w.timer);
        mem_write32(&ctx,rot+4,vfp_to_s(&ctx,3.14159265f));
        victor_pivot_pose(&ctx,&w,rot,i%2);
        assert(fabsf(cosf(vfp_from_s(mem_read32(&ctx,rot+4)))-cosf((i+1)*0.523598776f))<1e-5f);
    }
    mem_write32(&ctx,r+0x904,0x10007);
    mem_write32(&ctx,a+0x144,0x400);
    assert(victor_pivot(&ctx,&w)==0.f);
    mem_write32(&ctx,a+0x144,0);
    mem_write32(&ctx,r+0x920,0x401);
    assert(victor_pivot(&ctx,&w)==0.f);
}

static void test_native_time(void) {
    Context ctx = {.epoch=0xD7000020, .hz=60};
    assert(victor_motion(&ctx, 1) == 1.f);
    uint32_t other = 2;
    while (((other * 2654435761u) >> 22) != (2654435761u >> 22)) ++other;
    assert(victor_motion(&ctx, other) == 1.f);
    float steps = 0;
    for (unsigned i = 1; i <= 60; ++i) {
        tick(&ctx, i);
        steps += victor_motion(&ctx, 1);
        assert(victor_motion(&ctx, other) == 0.5f);
        assert(victor_motion(&ctx, 1) == 0.f);
        if (!(i & 1)) assert(victor_motion(&ctx, 2) == 1.f);
    }
    assert(steps == 30.f);
    ctx.epoch++;
    assert(victor_motion(&ctx, 1) == 1.f);
    ctx.hz = 30;
    assert(victor_motion(&ctx, 1) == 1.f);
    ctx.hz = 60;
    tick(&ctx, 1);
    assert(victor_motion(&ctx, 1) == 1.f);
}

static void put_words(Context *ctx, uint32_t m, const float w[12]) {
    for (unsigned j = 0; j < 12; ++j) mem_write32(ctx, m+4*j, vfp_to_s(ctx, w[j]));
}
static float get_word(Context *ctx, uint32_t m, unsigned j) {
    return vfp_from_s(mem_read32(ctx, m+4*j));
}

/* Bug C: solve_prev must track the endpoint on follow-handled draws too.
   Otherwise it stays frozen at walk start and the first stop draw writes
   a half-tile-step pull-back into the camera target (screen shake). */
static void test_solve_stop(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000061, .hz=60, .write_pages=pages};
    const uint32_t owner = 0x08000000;
    pages[owner >> 12] = ctx.mem;
    tick(&ctx, 2);
    victor_begin(&ctx);
    visual.camera.owner = owner;
    visual.view = visual.output = owner + 0x200;
    visual.target = owner + 0x400;
    mem_write32(&ctx, owner + 0x64, visual.target);
    const uint32_t actor = owner+0x500, route = owner+0x600;
    mem_write32(&ctx, route+0x904, (3u << 16) | 6);
    mem_write32(&ctx, route+0x914, vfp_to_s(&ctx, 117));
    mem_write32(&ctx, route+0xc0, vfp_to_s(&ctx, 5)); /* end = 99, step -3 */
    uint32_t w108 = vfp_to_s(&ctx, 108);
    mem_write32(&ctx, owner+0x6c, w108);
    mem_write32(&ctx, route+0x114, w108);
    mem_write32(&ctx, actor+0x154, w108);
    /* Idle draw seeds solve_prev at the walk-start endpoint. */
    victor_solve(&ctx, owner, 1);
    assert(mem_read32(&ctx, owner+0x6c) == w108);
    /* Mid-walk handled draw half-steps the target, end restores it. */
    mem_write32(&ctx, route+0x900, 1);
    victor_walk(&ctx, route, actor);
    victor_solve(&ctx, owner, 1);
    assert(get_word(&ctx, owner+0x6c, 0) == 109.5f);
    victor_solve(&ctx, owner, 0);
    assert(mem_read32(&ctx, owner+0x6c) == w108);
    /* Final handled draw at elapsed == duration: the endpoint itself must
       be left untouched (no elapsed-0.5 write into the real camera target,
       which polluted the eye state and shook on stop), and solve_prev must
       now be the final endpoint (99), not the walk-start endpoint (108). */
    uint32_t w99 = vfp_to_s(&ctx, 99);
    mem_write32(&ctx, route+0x904, (6u << 16) | 6);
    mem_write32(&ctx, owner+0x6c, w99);
    mem_write32(&ctx, route+0x114, w99);
    mem_write32(&ctx, actor+0x154, w99);
    victor_solve(&ctx, owner, 1);
    assert(get_word(&ctx, owner+0x6c, 0) == 99.f);
    assert(visual.solve_valid && vfp_from_s(visual.solve_prev[0]) == 99.f);
    victor_solve(&ctx, owner, 0);
    assert(mem_read32(&ctx, owner+0x6c) == w99);
    /* Stop draw: follow no longer handles; else-branch delta must be ~0,
       so no half-tile pull-back (103.5) is written into the target. */
    mem_write32(&ctx, route+0x900, 0);
    victor_solve(&ctx, owner, 1);
    assert(mem_read32(&ctx, owner+0x6c) == w99);
}

/* Bug B: a walk-start logic tick for skins/rigids presents the raw sample
   (the axis was stationary last tick); world roots still midpoint. */
static void test_walk_start(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000062, .hz=60, .write_pages=pages};
    const uint32_t m4 = 0x08000100, m2 = 0x08000200;
    pages[0x08000000 >> 12] = ctx.mem;
    float w100[12] = {1,0,0,100, 0,1,0,0, 0,0,1,0};
    float w104[12] = {1,0,0,104, 0,1,0,0, 0,0,1,0};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m4, w100); put_words(&ctx, m2, w100);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m4, w100); put_words(&ctx, m2, w100);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    tick(&ctx, 6); victor_begin(&ctx);
    put_words(&ctx, m4, w104); put_words(&ctx, m2, w104);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    assert(get_word(&ctx, m4, 3) == 104.f); /* rigid: raw, no lag */
    assert(get_word(&ctx, m2, 3) == 102.f); /* root: midpoint */
}

/* Euler-wrap twist on extra draws: rotation deviating far from the last
   logic pose while logic-to-logic rotation barely moved is restored to
   the logic rotation; a legit fast swing (large logic-to-logic change)
   is left alone. */
static void test_extra_twist(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000063, .hz=60, .write_pages=pages};
    const uint32_t m3 = 0x08000300, obj = 0x08000400;
    pages[0x08000000 >> 12] = ctx.mem;
    XYTransform a = pose(100, 0), a2 = pose(104, 0.087f), b = pose(108, 1.57079633f);
    float twist[12] = {1,0,0,106, 0,-0.511f,-0.859f,0, 0,0.859f,-0.511f,0};
    float swing[12] = {1,0,0,110, 0,0,-1,0, 0,1,0,0};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m3, a.v);
    victor_present_matrix(&ctx, 3, obj, m3);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m3, a2.v);
    victor_present_matrix(&ctx, 3, obj, m3);
    /* Extra draw samples the wrap-twisted rotation. */
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m3, twist);
    victor_present_matrix(&ctx, 3, obj, m3);
    assert(get_word(&ctx, m3, 5) == 1.f);        /* m11 restored to logic pose */
    assert(get_word(&ctx, m3, 3) == 106.f);      /* extra translation kept */
    /* Legit fast swing: logic pose itself rotated 90 degrees, so the
       extra rotation deviation must pass through untouched. */
    tick(&ctx, 6); victor_begin(&ctx);
    put_words(&ctx, m3, b.v);
    victor_present_matrix(&ctx, 3, obj, m3);
    tick(&ctx, 7);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m3, swing);
    victor_present_matrix(&ctx, 3, obj, m3);
    assert(get_word(&ctx, m3, 6) == -1.f);       /* m12 kept from extra */
    assert(get_word(&ctx, m3, 5) == 0.f);        /* m11 kept from extra */
}

/* Dropped swap: a logic draw begins but never presents, so the track
   misses it. The next logic midpoint must rebase on what the intervening
   extra presented instead of midpointing two-ticks-stale prev..cur
   (which duplicates the extra value, then jumps). */
static void test_dropped_gap(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000064, .hz=60, .write_pages=pages};
    const uint32_t m2 = 0x08000500, obj = 0x08000600;
    pages[0x08000000 >> 12] = ctx.mem;
    float w100[12] = {1,0,0,100, 0,1,0,0, 0,0,1,0};
    float w104[12] = {1,0,0,104, 0,1,0,0, 0,0,1,0};
    float w108[12] = {1,0,0,108, 0,1,0,0, 0,0,1,0};
    float w112[12] = {1,0,0,112, 0,1,0,0, 0,0,1,0};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m2, w100);
    victor_present_matrix(&ctx, 2, obj, m2);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m2, w104);
    victor_present_matrix(&ctx, 2, obj, m2);
    assert(get_word(&ctx, m2, 3) == 102.f);
    /* Extra presents the endpoint 104. */
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m2, w104);
    victor_present_matrix(&ctx, 2, obj, m2);
    /* Logic tick 6 begins but its draw is dropped: no presentation. */
    tick(&ctx, 6); victor_begin(&ctx);
    /* Extra tick 7 presents the dropped tick's endpoint 108. */
    tick(&ctx, 7);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m2, w108);
    victor_present_matrix(&ctx, 2, obj, m2);
    /* Next presented logic tick: midpoint(extra 108, raw 112) = 110,
       not the stale midpoint(prev 104, raw 112) = 108 duplicate. */
    tick(&ctx, 8); victor_begin(&ctx);
    put_words(&ctx, m2, w112);
    victor_present_matrix(&ctx, 2, obj, m2);
    assert(get_word(&ctx, m2, 3) == 110.f);
}

/* Turnaround: at a direction reversal the rigid shadow's raw sample still
   holds the root's previous endpoint while the root midpoint has moved on.
   The rigid must present the root midpoint (+ stale offset), not the stale
   raw shifted by the new delta (which steps it backwards then double). */
static void test_turnaround_rigid(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000065, .hz=60, .write_pages=pages};
    const uint32_t m4 = 0x08000100, m2 = 0x08000200;
    pages[0x08000000 >> 12] = ctx.mem;
    float w100[12] = {1,0,0,100, 0,1,0,0, 0,0,1,100};
    float w108[12] = {1,0,0,100, 0,1,0,0, 0,0,1,108};
    float w104[12] = {1,0,0,100, 0,1,0,0, 0,0,1,104};
    float stale[12] = {1,0,0,99, 0,1,0,0, 0,0,1,108};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m4, w100); put_words(&ctx, m2, w100);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m4, w108); put_words(&ctx, m2, w108);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    assert(get_word(&ctx, m2, 11) == 104.f);  /* root midpoint */
    assert(get_word(&ctx, m4, 11) == 108.f);  /* rigid raw (walk-start skip) */
    /* Intervening extra draw presents both endpoints (as in the real flow);
       without it the previous midpoint 104 still sits in the written table
       and the t6 raw sample (also exactly 104) is mistaken for it. */
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m4, w108); put_words(&ctx, m2, w108);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    tick(&ctx, 6); victor_begin(&ctx);
    put_words(&ctx, m4, stale); put_words(&ctx, m2, w104);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 4, 0x08001200, m4);
    assert(get_word(&ctx, m2, 11) == 106.f);  /* root midpoint after reversal */
    assert(get_word(&ctx, m4, 11) == 106.f);  /* rigid follows, no stale lag */
}

/* Clip seek: on a logic tick the game teleports a skin pose (cue-driven
   turn segment) while the world root barely moves. Root-matching would
   present the raw seek pose (one-frame snap-back); an axis whose own
   delta dominates the root's must present its own midpoint instead. */
static void test_seek_midpoint(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000066, .hz=60, .write_pages=pages};
    const uint32_t m3 = 0x08000700, m2 = 0x08000200;
    pages[0x08000000 >> 12] = ctx.mem;
    float w100[12] = {1,0,0,100, 0,1,0,0, 0,0,1,0};
    float wr101[12] = {1,0,0,101, 0,1,0,0, 0,0,1,0};
    float ws104[12] = {1,0,0,104, 0,1,0,0, 0,0,1,0};
    float wr1015[12] = {1,0,0,101.5f, 0,1,0,0, 0,0,1,0};
    float seek[12] = {1,0,0,89, 0,1,0,0, 0,0,1,0};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m2, w100); put_words(&ctx, m3, w100);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m2, wr101); put_words(&ctx, m3, ws104);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    /* Intervening extra presents both endpoints (see turnaround test). */
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m2, wr101); put_words(&ctx, m3, ws104);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    /* Seek tick: root moves 0.5, skin teleports -15 on x. */
    tick(&ctx, 6); victor_begin(&ctx);
    put_words(&ctx, m2, wr1015); put_words(&ctx, m3, seek);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    assert(get_word(&ctx, m3, 3) == 96.5f);  /* own midpoint(104, 89) */
}

/* Twist guard with a fast-rotating joint: logic-to-logic rotation change
   is already large, so the old hist<0.5*dmin gate never fired. The devs
   must dominate hist (dmin > 1.15*hist) to overwrite the extra rotation. */
static void test_twist_fast_hist(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000067, .hz=60, .write_pages=pages};
    const uint32_t m3 = 0x08000900, obj = 0x08001600;
    pages[0x08000000 >> 12] = ctx.mem;
    float r0[12]   = {1,0,0,100, 0,1,0,0, 0,0,1,0};
    float r06[12]  = {0.8253356f,0,0.56464247f,104, 0,1,0,0, -0.56464247f,0,0.8253356f,0};
    float r22[12]  = {-0.58850116f,0,0.8084964f,106, 0,1,0,0, -0.8084964f,0,-0.58850116f,0};
    float r15[12]  = {0.0707372f,0,0.997495f,108, 0,1,0,0, -0.997495f,0,0.0707372f,0};
    float r20[12]  = {-0.41614684f,0,0.9092974f,110, 0,1,0,0, -0.9092974f,0,-0.41614684f,0};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m3, r0);
    victor_present_matrix(&ctx, 3, obj, m3);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m3, r06);
    victor_present_matrix(&ctx, 3, obj, m3);
    /* Extra twirls far past both logic poses (dev 1.41, hist 0.56):
       rotation restored to the last logic pose, translation kept. */
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m3, r22);
    victor_present_matrix(&ctx, 3, obj, m3);
    assert(get_word(&ctx, m3, 0) == 0.8253356f);
    assert(get_word(&ctx, m3, 3) == 106.f);
    /* Logic swing to 1.5 rad (hist 0.75), extra extrapolates only to
       2.0 rad (dev 0.49 < 1.15*hist): passes through untouched. */
    tick(&ctx, 6); victor_begin(&ctx);
    put_words(&ctx, m3, r15);
    victor_present_matrix(&ctx, 3, obj, m3);
    tick(&ctx, 7);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m3, r20);
    victor_present_matrix(&ctx, 3, obj, m3);
    assert(get_word(&ctx, m3, 0) == -0.41614684f);
}

/* 11Z: extra-branch insane hold removed (it made lamppost glow blink
   at 60 Hz), so an extra draw passes its matrix through (HEAD). */
static void test_extra_insane(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000068, .hz=60, .write_pages=pages};
    const uint32_t m4 = 0x08000800, obj = 0x08001500;
    pages[0x08000000 >> 12] = ctx.mem;
    float w100[12] = {1,0,0,100, 0,1,0,0, 0,0,1,0};
    float w104[12] = {1,0,0,104, 0,1,0,0, 0,0,1,0};
    float junk[12] = {1,0,0,177, 0,1,0,108, 0,0,1,0};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m4, w100);
    victor_present_matrix(&ctx, 4, obj, m4);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m4, w104);
    victor_present_matrix(&ctx, 4, obj, m4);
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m4, junk);
    victor_present_matrix(&ctx, 4, obj, m4);
    assert(get_word(&ctx, m4, 3) == 177.f);  /* passthrough (HEAD) */
    assert(get_word(&ctx, m4, 7) == 108.f);
}

/* Seek on an axis the root did NOT midpoint (root turns in XZ, foot y
   teleports): the root-match cand loop used to skip non-midmask axes,
   presenting the raw seek pose. The seek must be own-midpointed here
   too. Root stays midpointed on X (endpoint extra -> skipmask clear);
   the skin is refreshed (advanced extra) so root-match runs. */
static void test_seek_outside_midmask(void) {
    static uint8_t *pages[0x8001];
    Context ctx = {.epoch=0xD7000069, .hz=60, .write_pages=pages};
    const uint32_t m2 = 0x08000200, m3 = 0x08000700;
    pages[0x08000000 >> 12] = ctx.mem;
    float w100[12]  = {1,0,0,100, 0,1,0,100, 0,0,1,100};
    float wr104[12] = {1,0,0,104, 0,1,0,100, 0,0,1,100};
    float ws104[12] = {1,0,0,104, 0,1,0,102, 0,0,1,100};
    float ws105[12] = {1,0,0,105, 0,1,0,103, 0,0,1,100};
    float wr106[12] = {1,0,0,106, 0,1,0,100, 0,0,1,100};
    float ws106[12] = {1,0,0,106, 0,1,0,113, 0,0,1,100};
    tick(&ctx, 2); victor_begin(&ctx);
    put_words(&ctx, m2, w100); put_words(&ctx, m3, w100);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    tick(&ctx, 4); victor_begin(&ctx);
    put_words(&ctx, m2, wr104); put_words(&ctx, m3, ws104);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    /* Extra: root holds its endpoint (stays midpointed next tick),
       skin advances (refreshed for root-match). */
    tick(&ctx, 5);
    visual.last = victor_now(&ctx);
    put_words(&ctx, m2, wr104); put_words(&ctx, m3, ws105);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    /* Seek tick: root y static (no Y in root midmask), skin y +11. */
    tick(&ctx, 6); victor_begin(&ctx);
    put_words(&ctx, m2, wr106); put_words(&ctx, m3, ws106);
    victor_present_matrix(&ctx, 2, 0x08001300, m2);
    victor_present_matrix(&ctx, 3, 0x08001400, m3);
    assert(get_word(&ctx, m3, 7) == 107.5f);  /* own midpoint(102, 113) */
    assert(get_word(&ctx, m3, 3) == 106.f);   /* x skipmasked: raw */
}

/* Effect-curve deviation helper: a sub-tick pulse (scale 0 -> 1) must
   read as gross deviation so victor_effects holds the logic pose; a
   smooth half-tick step must not. Translation words are excluded. */
static void test_words_dev(void) {
    float fa[12] = {1,0,0,10, 0,1,0,20, 0,0,1,30};
    float fp[12] = {0,0,0,99, 0,0,0,99, 0,0,0,99};
    float fs[12] = {1,0,0,55, 0,1.05f,0,66, 0,0,1,77};
    uint32_t a[12], p[12], s[12];
    memcpy(a, fa, sizeof a); memcpy(p, fp, sizeof p); memcpy(s, fs, sizeof s);
    assert(victor_words_dev(a, p) > 0.35f);
    assert(victor_words_dev(a, s) < 0.35f);
    assert(victor_words_dev(a, a) == 0.f);
}

int main(void) {
    Context trace_ctx = {0};
    uint32_t out[1+16*384];
    mem_write32(&trace_ctx, 12, 0x3f800000);
    victor_matrix(&trace_ctx, 3, 1, 0);
    victor_matrix(&trace_ctx, 3, 1, 4);
    assert(victor_frame_v1(out, 1) == 0);
    assert(victor_frame_v1(out, 17) == 17);
    assert(out[0] == 0 && out[1] == 3 && out[4] == 2 && out[8] == 0x3f800000);
    assert(victor_frame_v1(out, 17) == 1);
    for (unsigned i = 0; i < 385; ++i) victor_event(5,i,0,0,0,0);
    assert(victor_frame_v1(out, 1+16*384) == 1+16*384 && out[0] == 1);
    test_native_time();
    test_solve_stop();
    test_walk_start();
    test_extra_twist();
    test_dropped_gap();
    test_turnaround_rigid();
    test_seek_midpoint();
    test_twist_fast_hist();
    test_extra_insane();
    test_seek_outside_midmask();
    test_words_dev();
    test_pose_timing();
    test_timed_turn();
    test_patrol_pivot();
    test_scene();
    test_follow_pose();
    test_script_camera();
    test_lens_binding();
    test_shadow_draw();
    test_skin_shadow();
    test_player_shadow(0x4022a);
    test_player_shadow(0x50229);
    test_hair_pose();
    test_loop_wrap_defer();
    test_demo_clock();
    test_demo_order(0x00465238, 0x93c);
    test_demo_order(0x00468C44, 0x9e8);
    test_delayed_submission();
    test_cadence();
    test_rotations();
    test_scratch(0);
    test_scratch(1);
    return 0;
}
