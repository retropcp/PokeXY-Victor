uint32_t victor_demo_time(Context *, uint32_t, uint32_t, uint32_t);
void victor_eye_node(uint32_t);
int victor_use_eye(Context *, uint32_t);
void victor_bind(Context *, uint32_t, uint32_t);
uint32_t victor_draw_view(Context *, uint32_t);
void victor_override(Context *, uint32_t);
void victor_script(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_script_commit(Context *, uint32_t, uint32_t);
// The main thread collects live bindings during a normal logic step. Never
// retain guest memory mappings or queued work across a load/module change.
void victor_effect(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_walk(Context *, uint32_t, uint32_t);
void victor_shadow(Context *, uint32_t, uint32_t, uint32_t);
void victor_rigid(Context *, uint32_t, uint32_t);
void victor_shadow_skin(Context *, uint32_t, uint32_t);
void victor_present_matrix(Context *, unsigned, uint32_t, uint32_t);
void victor_skin(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
uint32_t victor_key(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_cast(Context *, uint32_t);
void victor_scene(Context *, uint32_t, uint32_t);
void victor_begin(Context *);
void victor_camera(Context *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_model(Context *, uint32_t, uint32_t, uint32_t);
void victor_view(Context *, uint32_t);
void victor_track(Context *, uint32_t, uint32_t);
void victor_hair_save(Context *, uint32_t);
void victor_hair_pose(Context *, uint32_t);
void victor_wrap_caller(Context *, uint32_t, uint32_t);
void victor_note_wrap(Context *, uint32_t, uint32_t, uint32_t);
void victor_note_seek(Context *, uint32_t, uint32_t);
void victor_wrap_before_advance(Context *, uint32_t, uint32_t);
void victor_hand(Context *, uint32_t, uint32_t);
uint32_t victor_hand_matrix(uint32_t, uint32_t);
int victor_zone(Context *, uint32_t);
int victor_sampling(void);
uint32_t victor_graph_mask(void);
void victor_render(Context *, uint32_t);
void victor_actor_position(Context *, uint32_t, uint32_t);
void victor_solve(Context *, uint32_t, int);

#ifdef VICTOR_VISUAL_IMPL
typedef struct {
    uint32_t owner, entry, type, binding;
} VictorTarget;

typedef struct {
    uint32_t actor, model, type, skeleton, entry;
} VictorModel;

typedef struct {
    uint32_t owner, entry, arg, type, binding;
    float frame;
    int split;
} VictorKey;

typedef struct {
    uint32_t route, actor, timer, x, z, turn;
    float turn_step, pivot;
    uint32_t rig;
} VictorWalk;

static _Thread_local struct {
    uint64_t start, last, logic_tick;
    uint32_t epoch, tls, count, models;
    int sampling, published, demo, model_seek, field_seen;
    struct { uint32_t dest, src; uint64_t tick; } links[2048];
    VictorKey keys[2][64];
    unsigned bank, used[2];
    uint32_t graph, graph_type, lens_owner, lens_type, cast, first_actor;
    struct { uint32_t pending, active, base, matrix[12], fov, distance; } script;
    VictorTarget camera, tracks[64];
    VictorModel bindings[64];
    struct { uint32_t link, node, matrix, type; } hands[8];
    unsigned hand_count;
    uint32_t hand_node, hand_pose;
    uint32_t hair_child, hair_bones, hair_saved[9][12], hair_prev30[9][12];
    uint32_t wrapped[32];
    unsigned wrap_count;
    // Actors whose logic-tick f_003A8E18 call came from f_0034EDD8 (0034EE7C)
    // or DllField+0x7BB80, both of which invoke vt[+0x18] when cur >= end.
    // Other callers (e.g. battle 0042BD48) do not wrap non-0x20 clips.
    uint32_t wrap_owners[32];
    unsigned wrap_owner_count;
    // Actors whose clip time jumped discontinuously (cue seek, e.g. a
    // 180-degree turn) on the current logic tick. The foot-shadow axis
    // override must not snap ahead of the game's own projection then.
    uint32_t seeked[32];
    unsigned seek_count;
    struct { uint32_t actor, epoch, last; } seek_last[64];
    struct { uint32_t actor, joint, node, slot, type, ready, foot_actor; } shadows[32];
    struct { uint32_t actor, binding, node, type, arg, second, second_type, entry; } skins[32];
    struct { uint32_t curve, node, slot, map, resource, time; } effects[32];
    unsigned shadow_count, skin_count, effect_count;
    VictorWalk walks[2][32];
    unsigned previous_walks;
    uint32_t walk_count, shot, solving, target_xyz[3];
    uint32_t solve_prev[3], solve_epoch, solve_tls, solve_owner;
    int solve_valid;
    uint32_t eye, output, world, target, view, lens, scene;
} visual;

static uint64_t victor_now(Context *ctx) {
    return mem_read32(ctx, 0x01F00118u) |
           ((uint64_t)mem_read32(ctx, 0x01F0011Cu) << 32);
}

static int victor_live(Context *ctx, uint32_t p, uint32_t size) {
    return p >= 0x08000000u && p < 0x40000000u && !(p & 3) &&
           ctx->write_pages[p >> 12] && ctx->write_pages[(p + size - 1) >> 12];
}

#ifndef VICTOR_FIELD_DEMO
#define VICTOR_FIELD_DEMO 0u
#endif

#ifndef VICTOR_FIELD
#define VICTOR_FIELD 0u
#endif

// 0037993C publishes the model pose only with all three bits in 0x52.
// Keep placement off for the intro and camera-only traversals.
uint32_t victor_graph_mask(void) { return visual.model_seek ? 0x5bu : 0x09u; }

void victor_begin(Context *ctx) {
    uint32_t previous = visual.epoch;
    visual.epoch = mem_read32(ctx, 0x01F00114u) == 0x58594454u && mem_read32(ctx,0x01F0010Cu) == 60u ?
                   mem_read32(ctx, 0x01F00120u) : 0;
    int demo = VICTOR_FIELD_DEMO != 0;
    if (previous != visual.epoch || visual.tls != ctx->tls || victor_now(ctx) < visual.start) {
        visual.logic_tick = 0;
        visual.wrap_count = 0;
        visual.field_seen = 0;
    }
    visual.logic_tick += 2;
    visual.previous_walks = visual.walk_count;
    if (demo != visual.demo || previous != visual.epoch || visual.tls != ctx->tls ||
        victor_now(ctx) - visual.start > 268111856ull / 20) {
        visual.used[visual.bank] = 0;
        visual.previous_walks = 0;
    }
    visual.demo = demo;
    visual.script.pending = visual.script.active = 0;
    visual.model_seek = 0;
    visual.published = 0;
    visual.graph = visual.cast = 0;
    visual.bank ^= 1;
    visual.used[visual.bank] = 0;
    visual.tls = ctx->tls;
    visual.start = visual.last = victor_now(ctx);
    visual.effect_count = 0;
    visual.shadow_count = visual.skin_count = visual.walk_count = visual.shot = visual.solving = 0;
    visual.hand_count = visual.hand_node = visual.hair_child = 0;
    visual.wrap_owner_count = 0;
    visual.seek_count = 0;
    visual.models = visual.count = visual.camera.owner = visual.view = 0;
}

int victor_sampling(void) { return visual.sampling; }

// A late presentation can cover several clock crossings, but the game
// still processes only one logic command. Use its committed timeline.
// Regular calls are two half-ticks apart. Only one intervening draw may
// consume a half-tick. This avoids charging the hitch twice on recovery.
uint64_t victor_pose_clock(Context *ctx, uint32_t epoch, uint64_t now) {
    if (visual.epoch != epoch || visual.tls != ctx->tls || !visual.logic_tick ||
        visual.last != now) return now;
    uint64_t tick = visual.logic_tick + (visual.last != visual.start);
    return tick * 268111856ull / 60;
}

static int victor_active(Context *ctx) {
    return !visual.sampling && visual.tls == ctx->tls &&
           (visual.epoch >> 24) == 0xD7 &&
           visual.epoch == mem_read32(ctx, 0x01F00120u);
}

// The field setter writes the local eye into +58/+68/+78. The regular
// graph walk copies it to +98/+a8/+b8. During a follow update the latter
// still contains the previous eye, while the look-at point is already live.
// Feed the new position directly to the view builder for that node only.
void victor_eye_node(uint32_t node) {
    if (visual.sampling == 2) visual.eye = node;
}

int victor_use_eye(Context *ctx, uint32_t node) {
    return visual.sampling == 2 && node == visual.eye && victor_live(ctx, node, 0xbc);
}

// The scene pass copies a view into each model at +0xbc. On a secondary
// draw use the live view only after the game has evaluated that same shot.
void victor_bind(Context *ctx, uint32_t dst, uint32_t src) {
    if (!victor_active(ctx) || !victor_live(ctx, dst, 48)) return;
    if (visual.graph && src == visual.lens_owner + 0x228u) visual.shot = src;
    unsigned i = (dst * 2654435761u) >> 21;
    visual.links[i].dest = dst;
    visual.links[i].src = src;
    visual.links[i].tick = visual.start;
}

uint32_t victor_draw_view(Context *ctx, uint32_t dst) {
    unsigned i = (dst * 2654435761u) >> 21;
    // The intro also submits auxiliary draws outside the scene copy loop.
    // Bind only a byte-identical normal view of the active camera.
    if (!visual.published && visual.shot && visual.last == visual.start &&
        victor_active(ctx) && victor_live(ctx, dst, 48) && victor_live(ctx, visual.shot, 48)) {
        for (unsigned j = 0; j < 48; j += 4)
            if (mem_read32(ctx, dst+j) != mem_read32(ctx, visual.shot+j)) return dst;
        victor_bind(ctx, dst, visual.shot);
    }
    if (!visual.published || visual.links[i].dest != dst ||
        visual.links[i].tick != visual.start || !victor_active(ctx) ||
        visual.last != victor_now(ctx)) return dst;
    uint32_t src = visual.links[i].src;
    return victor_live(ctx, src, 48) ? src : dst;
}

// DllField can replace the solver output with a scripted camera. Replaying
// the follow solver alone in that case alternates two unrelated angles.
void victor_override(Context *ctx, uint32_t output) {
    if (victor_active(ctx) && visual.output == output) visual.camera.owner = 0;
}

// DllFieldDemo+8C0 quantizes the playback clock. For a continuous
// sequence its requests can advance by 1, 0, 1, 2, ... ticks. Keep
// up to one committed tick in reserve, then release it when the clock
// repeats. Never pass a later time than the game requested. Leave
// pauses, larger seeks and the non-clocked path at +1600 alone.
uint32_t victor_demo_time(Context *ctx, uint32_t demo, uint32_t sequence, uint32_t requested) {
    if (!visual.demo || !victor_active(ctx) || !victor_live(ctx, demo, 0xb4) ||
        !victor_live(ctx, sequence, 0x182c) || mem_read32(ctx, demo + 0x14) != sequence ||
        mem_read32(ctx, demo + 0xac) != requested || !(mem_read32(ctx, demo + 0xb0) & 255u))
        return requested;
    uint32_t last = mem_read32(ctx, sequence + 0x1828);
    float prior = vfp_from_s(mem_read32(ctx, demo + 0xa8));
    float now = vfp_from_s(mem_read32(ctx, demo + 0xa4));
    if (!(now >= prior && now - prior <= 2.f) || last >= requested) return requested;
    if (last == 0 && requested == 1 && prior == 0.f && now == 1.f) return 0;
    return requested - last == 2 ? last + 1 : requested;
}

// Sequence cues seek directly to a frame. A paused, newly loaded or
// discontinuous cue must never inherit the previous sequence's velocity.
uint32_t victor_key(Context *ctx, uint32_t owner, uint32_t bits, uint32_t entry, uint32_t arg) {
    unsigned b = visual.bank;
    float frame = vfp_from_s(bits);
    if (!victor_active(ctx) || !victor_live(ctx, owner, 0x188) ||
        !(frame >= 0 && frame < 16777216.f)) return bits;
    uint32_t type = mem_read32(ctx, owner);
    if (entry != 0x0037C92Cu && !visual.demo) return bits;
    if (entry == 0x00397CF0u && (mem_read32(ctx, owner + 0x24) ||
        !(frame < vfp_from_s(mem_read32(ctx, owner + 0x20))))) return bits;
    uint32_t binding = 0;
    if (entry == 0x00451704u) {
        if (arg >= mem_read32(ctx, owner + 0x178)) return bits;
        binding = mem_read32(ctx, owner + 0x168);
    }
    // Multiple passes may seek the same channel. Only its final position
    // belongs to the rendered frame. Duplicate bindings consume one slot.
    unsigned slot = 0;
    for (; slot < visual.used[b]; ++slot) {
        VictorKey *k = &visual.keys[b][slot];
        if (k->owner == owner && k->entry == entry && k->arg == arg) break;
    }
    if (slot == 64) return bits;
    if (slot == visual.used[b]) ++visual.used[b];
    VictorKey *key = &visual.keys[b][slot];
    *key = (VictorKey){owner, entry, arg, type, binding, frame, 0};
    for (unsigned i = 0; i < visual.used[b ^ 1]; ++i) {
        const VictorKey *prev = &visual.keys[b ^ 1][i];
        if (prev->owner == owner && prev->entry == entry && prev->arg == arg &&
            prev->type == type && prev->binding == binding) {
            float step = frame - prev->frame;
            if (step > 0.f && step <= 2.f) {
                // Split a committed seek into two native curve evaluations.
                // Never read beyond the script time or blend rendered poses.
                key->split = 1;
                return vfp_to_s(ctx, frame - 0.5f * step);
            }
            break;
        }
    }
    return bits;
}

void victor_cast(Context *ctx, uint32_t owner) {
    if (!victor_active(ctx) || !victor_live(ctx, owner, 8)) return;
    visual.cast = owner;
    visual.first_actor = mem_read32(ctx, owner + 4);
}

void victor_scene(Context *ctx, uint32_t scene, uint32_t camera) {
    // The title and demo renderer issue several passes for the same view.
    // Only a scene with an explicit camera cue needs an extra traversal.
    if (!victor_active(ctx) || visual.graph || !visual.used[visual.bank] ||
        !victor_live(ctx, scene, 0x40) || !victor_live(ctx, camera, 0xb0)) return;
    uint32_t type = mem_read32(ctx, scene);
    if (type < 0x100000 || type >= 0x800000 || mem_read32(ctx, type + 8) != 0x0037C014u ||
        mem_read32(ctx, type + 16) != 0x0037BE74u) return;
    visual.graph = scene;
    visual.graph_type = type;
    visual.lens_owner = camera;
    visual.lens_type = mem_read32(ctx, camera);
}

// DllField +2180C/+218C0 address the active camera's zone controller.
// Its own eased curve can handle a boundary without a one-draw snap.
int victor_zone(Context *ctx, uint32_t zone) {
    return visual.camera.owner && zone == visual.camera.owner + 0xacu &&
           visual.tls == ctx->tls && (visual.epoch >> 24) == 0xD7 &&
           visual.epoch == mem_read32(ctx, 0x01F00120u) &&
           mem_read32(ctx, 0x01F0010Cu) == 60;
}

void victor_camera(Context *ctx, uint32_t entry, uint32_t owner,
                   uint32_t output, uint32_t world, uint32_t target) {
    if (!victor_active(ctx) || !victor_live(ctx, owner, 0x140) ||
        !victor_live(ctx, output, 4) || !victor_live(ctx, world, 0xb10) ||
        !victor_live(ctx, target, 4)) return;
    visual.camera = (VictorTarget){owner, entry, mem_read32(ctx, target),
                                  mem_read32(ctx, world + 0x14)};
    visual.field_seen = 1;
    visual.view = 0;
    visual.output = output;
    visual.world = world;
    visual.target = target;
}

// Only publish through the same camera object that the normal field pass
// refreshed. The solver writes eye and target, not the final view matrices.
void victor_view(Context *ctx, uint32_t output) {
    if (!victor_active(ctx) || (!visual.camera.owner && !visual.script.active) || visual.output != output ||
        !victor_live(ctx, output, 0xb0)) return;
    visual.view = output;
    visual.lens = mem_read32(ctx, output + 0x94);
    visual.scene = mem_read32(ctx, output + 0x9c);
}

void victor_track(Context *ctx, uint32_t owner, uint32_t caller) {
    if (!victor_active(ctx) || visual.count == 64 || !victor_live(ctx, owner, 0x188)) return;
    for (unsigned i = 0; i < visual.count; ++i)
        if (visual.tracks[i].owner == owner) return;
    visual.tracks[visual.count++] = (VictorTarget){
        owner, caller == 0x003A91A0u ? 0x003A8E18u : 0x003A7768u,
        mem_read32(ctx, owner), mem_read32(ctx, owner + 0x44)};
}

// The two model classes share a skeleton slot but store the actor at
// different offsets. Keep the publisher that the game actually called.
static int victor_model_matches(Context *ctx, uint32_t model, uint32_t actor, uint32_t entry) {
    uint32_t offset;
    switch (entry) {
        case 0x00465238u: offset = 0x93c; break;
        case 0x00468C44u: offset = 0x9e8; break;
        default: return 0;
    }
    return victor_live(ctx, actor, 0x188) && victor_live(ctx, model, offset + 12) &&
           mem_read32(ctx, model + offset) == actor;
}

void victor_model(Context *ctx, uint32_t model, uint32_t actor, uint32_t entry) {
    if (!victor_active(ctx) || visual.models == 64 ||
        !victor_model_matches(ctx, model, actor, entry)) return;
    visual.bindings[visual.models++] = (VictorModel){
        actor, model, mem_read32(ctx, model), mem_read32(ctx, model + 0x6c), entry};
}

static uint32_t victor_invoke(Context *call, uint32_t entry, uint32_t object,
                              uint32_t arg, uint32_t second) {
    Code proc = call->host->lookup(call, entry);
    if (!proc) return 0;
    call->r[0] = object;
    call->r[1] = arg;
    call->r[2] = second;
    call->r[3] = 0;
    call->r[14] = 0x0010E704u;
    call->r[15] = entry;
    return proc(call);
}

static uint32_t victor_publish(Context *call, uint32_t entry, uint32_t object, uint32_t arg) {
    return victor_invoke(call, entry, object, arg, 0);
}

// DllField+741D8 enters the scripted eye/target controller. Run the
// original evaluator against a private copy at the half tick. The normal
// call still owns transitions, world flags and the integer timer.
static int victor_script_moving(uint32_t durations, uint32_t transition, uint32_t state) {
    unsigned count = state >> 16;
    if (transition >> 24 == 1) return (transition & 65535) > 1;
    if (((transition >> 16) & 255) == 1) return durations != 0;
    if ((state & 255) != 1) return count > 1;
    return count < (durations & 65535) || count < (durations >> 16);
}

void victor_script(Context *ctx, uint32_t output, uint32_t sp, uint32_t fov, uint32_t base) {
    if (!victor_active(ctx) || visual.output != output || !visual.camera.owner) return;
    visual.script.pending = visual.script.active = 0;
    uint32_t p = output + 0x1a4;
    if (!victor_live(ctx, p, 0x130) || !victor_script_moving(mem_read32(ctx,p+0x50),
        mem_read32(ctx,p+0x60), mem_read32(ctx,p+0x64)) || (sp & 7) || sp < 8192 ||
        !victor_live(ctx, sp-8192, 4096) || !victor_live(ctx, sp-4096, 4096) ||
        !victor_live(ctx, sp, 0xe8) || mem_read32(ctx, base+0x382c) != 0x004548F4u) return;
    Code proc = ctx->host->lookup(ctx, 0x004548F4u);
    if (!proc) return;
    uint32_t tmp = sp - 0x240, copy = tmp + 0x100;
    for (unsigned i = 0; i < 0x130; i += 4) mem_write32(ctx, copy+i, mem_read32(ctx,p+i));
    for (unsigned i = 0; i < 0xe8; i += 4) {
        uint32_t v = mem_read32(ctx, sp+i);
        if (i < 24 && i != 8) {
            if (v < sp+24 || v > sp+0xe4) return;
            v = tmp + (v-sp);
        }
        mem_write32(ctx, tmp+i, v);
    }
    Context c = *ctx;
    uint32_t fp[32] = {fov}, status = *ctx->fpscr;
    c.vfp = fp; c.fpscr = &status; c.budget = 1000000; c.exclusive = 0;
    c.r[0] = copy; c.r[1] = tmp+0x88; c.r[2] = tmp+0x80; c.r[3] = tmp+0xdc;
    c.r[13] = tmp; c.r[14] = 0x0010E704u; c.r[15] = 0x004548F4u;
    visual.sampling = 3;
    int ok = proc(&c) == 0x0010E704u && !c.exit && c.r[13] == tmp && c.r[0] == 1;
    visual.sampling = 0;
    if (!ok) return;
    for (unsigned i=0; i<12; ++i) visual.script.matrix[i] = mem_read32(ctx,tmp+0x88+4*i);
    visual.script.distance = mem_read32(ctx,tmp+0xdc);
    visual.script.fov = mem_read32(ctx,tmp+0x80);
    visual.script.pending = sp;
    visual.script.base = base;
}

// Swap only the camera outputs. Retain the exact committed endpoint for
// the next draw, including FOV and target distance.
void victor_script_commit(Context *ctx, uint32_t output, uint32_t sp) {
    if (!victor_active(ctx) || visual.output != output || !sp || visual.script.pending != sp) return;
    for (unsigned i=0; i<14; ++i) {
        uint32_t addr = sp + (i < 12 ? 0x88+4*i : i == 12 ? 0xdc : 0x80);
        uint32_t *slot = i < 12 ? &visual.script.matrix[i] :
                         i == 12 ? &visual.script.distance : &visual.script.fov;
        uint32_t end = mem_read32(ctx, addr);
        mem_write32(ctx, addr, *slot);
        *slot = end;
    }
    visual.script.pending = 0;
    visual.script.active = output;
}

static int victor_script_end(Context *ctx, uint32_t sp) {
    uint32_t p = visual.script.active, base = visual.script.base;
    if (p != visual.view || p != visual.output || !victor_live(ctx,p,0xb0) ||
        mem_read32(ctx,p+0x94) != visual.lens || mem_read32(ctx,p+0x9c) != visual.scene ||
        mem_read32(ctx,base+0x382c) != 0x004548F4u) return 1;
    Context c = *ctx;
    uint32_t fp[32] = {visual.script.distance}, status = *ctx->fpscr;
    c.vfp = fp; c.fpscr = &status; c.budget = 1000000; c.exclusive = 0;
    sp -= 48;
    c.r[13] = sp;
    for (unsigned i=0; i<12; ++i) mem_write32(ctx,sp+4*i,visual.script.matrix[i]);
    if (victor_publish(&c,base+0x807b8,p,sp) != 0x0010E704u || c.exit || c.r[13] != sp) return 0;
    fp[0] = visual.script.fov;
    if (victor_publish(&c,mem_read32(ctx,base+0x9dc),p,0) != 0x0010E704u || c.exit || c.r[13] != sp) return 0;
    return victor_publish(&c,0x003609A8u,p,1) == 0x0010E704u && !c.exit && c.r[13] == sp;
}

// The Vaniville walker has 28 joints and two contact chains. The player
// uses a different rig and movement slot. Leave unverified rigs alone.
static int victor_walker(Context *ctx, uint32_t actor) {
    return victor_live(ctx, actor, 0x1a0) &&
        (mem_read32(ctx, actor+0x4c) & 0xffff) == 0x021cu &&
        !(mem_read32(ctx, actor+0x144) & 0x400u);
}

// A patrol command may set the opposite facing in one tick, without
// a timed turn. Read the previous heading before 003A9154 replaces it.
// Only use it on a continuous seven-tick tile walk from the same point.
static float victor_pivot(Context *ctx, VictorWalk *w) {
    const uint32_t r = w->route, a = w->actor;
    uint32_t timer = mem_read32(ctx, r+0x904);
    if ((timer & 65535) != 7 || (mem_read32(ctx,r+0x920) & 65535) ||
        (mem_read32(ctx, r+0xc) & 255) == 255 || !victor_walker(ctx,a)) return 0;
    w->rig = mem_read32(ctx,a+0x44);
    if (!w->rig) return 0;
    if (timer != 0x10007) {
        for (unsigned j = 0; j < visual.previous_walks; ++j) {
            const VictorWalk *p = &visual.walks[visual.bank ^ 1][j];
            if (p->actor == a && p->route == r && p->rig == w->rig &&
                p->timer + 0x10000 == timer) return p->pivot;
        }
        return 0;
    }
    if (mem_read32(ctx,a+0x188) != mem_read32(ctx,r+0x914) ||
        mem_read32(ctx,a+0x190) != mem_read32(ctx,r+0x91c)) return 0;
    float x = vfp_from_s(mem_read32(ctx,r+0x1c));
    float z = vfp_from_s(mem_read32(ctx,r+0x24));
    if (!((fabsf(x)==1.f && z==0.f) || (fabsf(z)==1.f && x==0.f))) return 0;
    float pitch = fabsf(vfp_from_s(mem_read32(ctx,a+0x194)));
    float yaw = vfp_from_s(mem_read32(ctx,a+0x198));
    float roll = fabsf(vfp_from_s(mem_read32(ctx,a+0x19c)));
    if (!(fabsf(pitch-roll)<0.001f && (pitch<0.001f || fabsf(pitch-3.141593f)<0.001f)
          && fabsf(yaw)<1.571f)) return 0;
    float sx = sinf(yaw), sz = cosf(yaw) * (pitch > 1.f ? -1.f : 1.f);
    float dot = sx*x+sz*z, cross = sx*z-sz*x;
    if (dot < -0.9999f) return 3.14159265f;
    return fabsf(cross)>0.9999f ? copysignf(1.57079633f,cross) : 0;
}

// Rotate the pose input at 30 degrees per draw. The route, actor facing,
// clip time and terrain solver retain their normal gameplay values.
static void victor_pivot_pose(Context *ctx, const VictorWalk *w, uint32_t rot, int extra) {
    if (!w->pivot || !w->timer || w->rig != mem_read32(ctx,w->actor+0x44) ||
        mem_read32(ctx,w->route+0x904) != w->timer) return;
    unsigned phase = 2*(w->timer >> 16) - 1 + extra;
    float left = fabsf(w->pivot) - phase*0.523598776f;
    if (!(left > 0.0001f)) return;
    float x = vfp_from_s(mem_read32(ctx,w->route+0x1c));
    float z = vfp_from_s(mem_read32(ctx,w->route+0x24));
    float yaw = vfp_from_s(mem_read32(ctx,rot+4));
    float pitch = fabsf(vfp_from_s(mem_read32(ctx,rot)));
    if (!(fabsf(sinf(yaw)-x)<0.001f &&
          fabsf(cosf(yaw)*(pitch>1.f?-1.f:1.f)-z)<0.001f)) return;
    mem_write32(ctx,rot,0);
    mem_write32(ctx,rot+4,vfp_to_s(ctx,atan2f(x,z)+copysignf(left,w->pivot)));
    mem_write32(ctx,rot+8,0);
}

// DllField+6325C resolves the movement record for this field actor.
// +904 packs duration and elapsed steps. Only sample a committed straight
// tile move whose start, destination and current world position agree.
void victor_walk(Context *ctx, uint32_t route, uint32_t actor) {
    if (!victor_active(ctx) || !victor_live(ctx, route, 0x924) ||
        !victor_live(ctx, actor, 0x188)) return;
    uint32_t state = mem_read32(ctx, route + 0x900);
    if (state < 1 || state > 3) return;
    unsigned i = 0;
    while (i < visual.walk_count && visual.walks[visual.bank][i].actor != actor) ++i;
    if (i == 32) return;
    VictorWalk *w = &visual.walks[visual.bank][i];
    if (i == visual.walk_count || w->route != route) {
        *w = (VictorWalk){.route=route, .actor=actor};
        if (state == 1 && !visual.demo) w->pivot = victor_pivot(ctx, w);
    }
    if (i == visual.walk_count) ++visual.walk_count;
}

static int victor_follow_position(Context *ctx, uint32_t position, unsigned index,
                                  int camera_target) {
    VictorWalk *w = &visual.walks[visual.bank][index];
    uint32_t r = w->route, walker = w->actor;
    if (!victor_live(ctx, r, 0x920) || !victor_live(ctx, walker, 0x188) ||
        mem_read32(ctx, r + 0x900) - 1u > 1u) return 0;
    uint32_t timer = mem_read32(ctx, r + 0x904);
    unsigned duration = timer & 0xffff, elapsed = timer >> 16;
    if (duration < 2 || duration > 60 || !elapsed || elapsed > duration) return 0;

    for (unsigned i = 0; i < 12; i += 4) {
        uint32_t word = mem_read32(ctx, position + i);
        if (word != mem_read32(ctx, r + 0x114 + i) ||
            word != mem_read32(ctx, walker + 0x154 + i)) return 0;
    }
    // A completed tile can stay selected indefinitely. A held timer and
    // endpoint must not insert the last half-step again on every draw.
    w->timer = timer;
    w->x = mem_read32(ctx, position);
    w->z = mem_read32(ctx, position+8);
    for (unsigned j = 0; j < visual.previous_walks; ++j) {
        const VictorWalk *prev = &visual.walks[visual.bank ^ 1][j];
        if (prev->actor == walker && prev->route == r && prev->timer == timer &&
            prev->x == w->x && prev->z == w->z) return 0;
    }
    int changed = 0;
    for (unsigned i = 0; i <= 8; i += 8) {
        float start = vfp_from_s(mem_read32(ctx, r + 0x914 + i));
        float end = 18.f * vfp_from_s(mem_read32(ctx, r + 0xc0 + i)) + 9.f;
        float distance = end - start;
        if (distance != 18.f && distance != -18.f) continue;
        float step = distance / duration;
        float error = vfp_from_s(mem_read32(ctx, position+i)) - (start + step * elapsed);
        if (error > -0.001f && error < 0.001f) {
            /* At the completing tick the position already is the endpoint.
               For the camera target (camera_target), writing elapsed-0.5
               feeds a half-step-back target into the real camera solver,
               whose eye state then settles back exponentially on the stop
               draws (screen shake): report handled but leave the endpoint
               untouched. Actor pose stacks keep the half-step write. */
            if (elapsed < duration || !camera_target)
                mem_write32(ctx, position+i, vfp_to_s(ctx, start + step * (elapsed - 0.5f)));
            changed = 1;
        }
    }
    return changed;
}

// The turn command overlays the tile command. +904 is angular distance
// in radians, +920/+921 are elapsed and total ticks. The direction
// vectors at +34 and +1c determine which way the game turned, even when
// the Euler representation flips at a right angle. Only change the
// evaluator's temporary copy, leaving the authoritative facing intact.
static void victor_turn(Context *ctx, VictorWalk *walk, uint32_t rotation) {
    uint32_t route = walk->route;
    uint32_t clock = mem_read32(ctx, route+0x920);
    unsigned duration = (clock >> 8) & 255, elapsed = clock & 255;
    if (duration < 2 || duration > 60 || elapsed == 0 || elapsed > duration) return;
    float angle = vfp_from_s(mem_read32(ctx, route+0x904));
    if (!(angle > 0.0001f && angle <= 3.1416f)) return;
    float ax = vfp_from_s(mem_read32(ctx, route+0x34));
    float az = vfp_from_s(mem_read32(ctx, route+0x3c));
    float bx = vfp_from_s(mem_read32(ctx, route+0x1c));
    float bz = vfp_from_s(mem_read32(ctx, route+0x24));
    float cross = az*bx - ax*bz;
    float step = angle / duration;
    if (elapsed == duration) {
        // The game overwrites the prior direction when it completes a
        // turn. Use the sign of the same command's penultimate tick once.
        unsigned i = 0;
        for (; i < visual.previous_walks; ++i) {
            VictorWalk *prev = &visual.walks[visual.bank ^ 1][i];
            if (prev->actor == walk->actor && prev->route == route &&
                prev->turn + 1 == (clock & 65535) && fabsf(fabsf(prev->turn_step)-step) < 0.0001f) {
                cross = prev->turn_step;
                break;
            }
        }
        if (i == visual.previous_walks) return;
    } else {
        if (!(fabsf(cross) > 0.0001f && fabsf(cross) <= 1.001f &&
              fabsf(ax*bx + az*bz - cosf(step)) < 0.001f)) return;
        walk->turn = clock & 65535;
        walk->turn_step = cross > 0 ? step : -step;
        // A script can pause with the same turn command still selected.
        // Keep the endpoint until the turn clock actually advances.
        for (unsigned j = 0; j < visual.previous_walks; ++j) {
            const VictorWalk *prev = &visual.walks[visual.bank ^ 1][j];
            if (prev->actor == walk->actor && prev->route == route &&
                prev->turn == walk->turn && prev->turn_step == walk->turn_step) return;
        }
    }
    float x = fabsf(vfp_from_s(mem_read32(ctx, rotation)));
    float z = fabsf(vfp_from_s(mem_read32(ctx, rotation+8)));
    if (!(x < 0.001f && z < 0.001f)) {
        if (!(fabsf(x-3.141593f) < 0.001f && fabsf(z-3.141593f) < 0.001f)) return;
        step = -step;
    }
    float y = vfp_from_s(mem_read32(ctx, rotation+4));
    mem_write32(ctx, rotation+4, vfp_to_s(ctx, y - (cross > 0 ? step : -step)*0.5f));
}

// 00382614 samples a node's own animation. The field advances its
// clock later in the same tick at 0036B15C. Record the actual evaluator
// arguments so an extra draw can consume part of that committed advance.
void victor_effect(Context *ctx, uint32_t curve, uint32_t object, uint32_t binding, uint32_t time) {
    uint32_t slot = binding-8, node = object-0x38;
    if (!victor_active(ctx) || visual.demo || visual.effect_count == 32) return;
    if (!victor_live(ctx,slot,0x3c) || !victor_live(ctx,node,0x17c) ||
        mem_read32(ctx,slot) != 0x0059B1B0u || mem_read32(ctx,slot+0x10) != node ||
        mem_read32(ctx,slot+0x2c) != time || mem_read32(ctx,slot+0x30) != 0x3f800000u) return;
    // A single rigid transform track owns this node. Never replace
    // a character skin, a compound effect or a hand attachment.
    if (mem_read32(ctx,node) != 0x0059E724u || mem_read32(ctx,node+0x40) != 1 ||
        mem_read32(ctx,node+0x178) != 1) return;
    uint32_t resource = mem_read32(ctx,slot+0x1c);
    if (!victor_live(ctx,resource,16) || mem_read32(ctx,resource+12) != curve) return;
    unsigned i = 0;
    while (i < visual.effect_count && visual.effects[i].slot != slot) ++i;
    if (i == visual.effect_count) ++visual.effect_count;
    visual.effects[i].curve = curve;
    visual.effects[i].node = node;
    visual.effects[i].slot = slot;
    visual.effects[i].resource = resource;
    visual.effects[i].map = mem_read32(ctx,binding);
    visual.effects[i].time = time;
}

float victor_words_dev(const uint32_t *a, const uint32_t *b) {
    float dev = 0.f;
    for (unsigned j = 0; j < 12; ++j) {
        if (j == 3 || j == 7 || j == 11) continue;
        float d = vfp_from_s(a[j]) - vfp_from_s(b[j]); if (d < 0.f) d = -d;
        if (d > dev) dev = d;
    }
    return dev;
}

static int victor_effects(Context *ctx, uint32_t sp) {
    Context c = *ctx;
    uint32_t fp[32] = {0}, status = *ctx->fpscr;
    c.vfp = fp; c.fpscr = &status; c.budget = 1000000; c.exclusive = 0; c.r[13] = sp;
    for (unsigned i=0; i<visual.effect_count; ++i) {
        uint32_t p = visual.effects[i].slot, node = visual.effects[i].node;
        uint32_t resource = visual.effects[i].resource, curve = visual.effects[i].curve;
        if (!victor_live(ctx,p,0x3c) || !victor_live(ctx,node,0x17c) ||
            mem_read32(ctx,node+0x178) != 1 || mem_read32(ctx,node) != 0x0059E724u || mem_read32(ctx,node+0x40) != 1 ||
            !victor_live(ctx,resource,16) || mem_read32(ctx,resource+12) != curve ||
            mem_read32(ctx,p+0x1c) != resource || mem_read32(ctx,p) != 0x0059B1B0u ||
            mem_read32(ctx,p+8) != visual.effects[i].map || mem_read32(ctx,p+0x10) != node) continue;
        float before = vfp_from_s(visual.effects[i].time);
        float after = vfp_from_s(mem_read32(ctx,p+0x2c));
        if (!(before >= 0 && after-before == 1.f)) continue;
        uint32_t held[12], got[12];
        for (unsigned j = 0; j < 12; ++j) held[j] = mem_read32(ctx, node+0x38+4*j);
        fp[0] = vfp_to_s(ctx,before+0.5f);
        if (victor_invoke(&c,0x00532DC4u,curve,node+0x38,p+8) != 0x0010E704u ||
            c.exit || c.r[13] != sp) return 0;
        /* A curve that pulses within one tick (e.g. a lamppost glow
           sprite) reads ON at time+0.5 but OFF at every integer the
           game samples: our extra evaluation manufactures a 30 Hz
           blink. When the half-tick sample deviates grossly from the
           logic pose, hold the logic pose for this frame (the prop
           then steps at stock cadence) instead of publishing the
           pulse peak. */
        for (unsigned j = 0; j < 12; ++j) got[j] = mem_read32(ctx, node+0x38+4*j);
        if (victor_words_dev(held, got) > 0.35f)
            for (unsigned j = 0; j < 12; ++j)
                mem_write32(ctx, node+0x38+4*j, held[j]);
        if (victor_publish(&c,0x003095F4u,node,0) != 0x0010E704u ||
            c.exit || c.r[13] != sp) return 0;
    }
    return 1;
}

// 003A8FD0 copies the actor's world position into the evaluator stack.
// Only adjust that copy, after the logic pose cache has been updated.
void victor_actor_position(Context *ctx, uint32_t actor, uint32_t position) {
    int extra = visual.sampling == 1 && visual.tls == ctx->tls;
    if (!extra && !victor_active(ctx)) return;
    for (unsigned i = 0; i < visual.walk_count; ++i) {
        VictorWalk *w = &visual.walks[visual.bank][i];
        if (actor != w->actor || !victor_live(ctx, w->route, 0x924)) continue;
        if (extra || victor_follow_position(ctx, position, i, 0))
            victor_pivot_pose(ctx, w, position+12, extra);
        else
            victor_turn(ctx, w, position+12);
        return;
    }
}

// The regular solve uses the committed half-step. Restore the actual
// target before returning so the second solve and logic see the endpoint.
void victor_solve(Context *ctx, uint32_t owner, int begin) {
    if (!begin && owner && owner == visual.solving && visual.tls == ctx->tls) {
        if (mem_read32(ctx, owner + 0x64) == visual.target)
            for (unsigned i = 0; i < 3; ++i)
                mem_write32(ctx, owner + 0x6c + 4*i, visual.target_xyz[i]);
        visual.solving = 0;
    } else if (begin && victor_active(ctx) && visual.camera.owner == owner &&
               !visual.solving && victor_live(ctx, owner, 0x140) &&
               mem_read32(ctx, owner+0x64) == visual.target) {
        uint32_t cur[3] = {
            mem_read32(ctx, owner + 0x6c), mem_read32(ctx, owner + 0x70),
            mem_read32(ctx, owner + 0x74)
        };
        int handled = 0;
        for (unsigned i = 0; i < visual.walk_count; ++i)
            if (victor_follow_position(ctx, owner + 0x6c, i, 1)) { handled = 1; break; }
        if (handled) {
            for (unsigned i = 0; i < 3; ++i) visual.target_xyz[i] = cur[i];
            visual.solving = owner;
            /* Keep solve_prev at the endpoint of the previous draw even when
               the follow path handled this draw. Otherwise it stays frozen at
               walk start for the whole tile walk, and the first stop draw
               computes d = final - walk_start and writes a half-tile-step
               pull-back into the camera target (screen shake on stop). */
            for (unsigned i = 0; i < 3; ++i) visual.solve_prev[i] = cur[i];
            visual.solve_epoch = visual.epoch;
            visual.solve_tls = visual.tls;
            visual.solve_owner = owner;
            visual.solve_valid = 1;
        } else {
            int valid = visual.solve_valid && visual.solve_epoch == visual.epoch &&
                        visual.solve_tls == visual.tls && visual.solve_owner == owner;
            if (valid) {
                float f[3], p[3], d[3];
                int moved = 0, sane = 1;
                for (unsigned i = 0; i < 3; ++i) {
                    f[i] = vfp_from_s(cur[i]);
                    p[i] = vfp_from_s(visual.solve_prev[i]);
                    d[i] = f[i] - p[i];
                    if (d[i] > 0.0001f || d[i] < -0.0001f) moved = 1;
                    if (d[i] > 96.f || d[i] < -96.f) sane = 0;
                }
                if (moved && sane) {
                    for (unsigned i = 0; i < 3; ++i) {
                        visual.target_xyz[i] = cur[i];
                        mem_write32(ctx, owner + 0x6c + 4*i,
                                    vfp_to_s(ctx, f[i] - 0.5f * d[i]));
                    }
                    visual.solving = owner;
                }
            }
            for (unsigned i = 0; i < 3; ++i) visual.solve_prev[i] = cur[i];
            visual.solve_epoch = visual.epoch;
            visual.solve_tls = visual.tls;
            visual.solve_owner = owner;
            visual.solve_valid = 1;
        }
    }
}

static int victor_attached(Context *ctx, VictorModel pair) {
    return pair.skeleton && victor_model_matches(ctx, pair.model, pair.actor, pair.entry) &&
           mem_read32(ctx, pair.model) == pair.type &&
           mem_read32(ctx, pair.model + 0x6c) == pair.skeleton;
}

// DllField+DACF0 attaches a separate scene node to RHand. Its normal
// update also performs setup. On a visual pass reuse the bound joint
// and run only the game's node evaluator with its fresh world matrix.
void victor_hand(Context *ctx, uint32_t link, uint32_t matrix) {
    if (!victor_active(ctx) || visual.hand_count == 8 || !victor_live(ctx, link, 8) ||
        !victor_live(ctx, matrix, 48) || mem_read32(ctx, link + 4) != matrix - 0x30) return;
    uint32_t node = mem_read32(ctx, link);
    if (!victor_live(ctx, node, 0x148)) return;
    uint32_t type = mem_read32(ctx, node);
    if (type < 0x100000 || type >= 0x800000 || mem_read32(ctx, type + 0x38) != 0x003095F4u) return;
    for (unsigned i = 0; i < visual.hand_count; ++i)
        if (visual.hands[i].link == link) return;
    unsigned i = visual.hand_count++;
    visual.hands[i].link = link;
    visual.hands[i].node = node;
    visual.hands[i].matrix = matrix;
    visual.hands[i].type = type;
}

uint32_t victor_hand_matrix(uint32_t node, uint32_t original) {
    return visual.hand_node && visual.hand_node == node ? visual.hand_pose : original;
}

static int victor_publish_hands(Context *call, uint32_t sp, uint32_t actor) {
    if (!visual.hand_count) return 1;
    uint32_t joints = mem_read32(call, actor + 0x44);
    uint32_t count = mem_read32(call, actor + 0x4c) & 0xff;
    uint32_t stride = mem_read32(call, actor + 0x50) & 0xffff;
    if (!joints || stride < 0x60) return 1;
    for (unsigned i = 0; i < visual.hand_count; ++i) {
        uint32_t link = visual.hands[i].link, node = visual.hands[i].node;
        uint32_t matrix = visual.hands[i].matrix;
        uint32_t delta = matrix - 0x30 - joints;
        if (delta % stride || delta / stride >= count ||
            !victor_live(call, link, 8) || mem_read32(call, link) != node ||
            mem_read32(call, link + 4) != matrix - 0x30 || !victor_live(call, matrix, 48) ||
            !victor_live(call, node, 0x148) || mem_read32(call, node) != visual.hands[i].type) continue;
        visual.hand_node = node;
        visual.hand_pose = matrix;
        uint32_t result = victor_publish(call, 0x003095F4u, node, 0);
        visual.hand_node = 0;
        if (result != 0x0010E704u || call->exit || call->r[13] != sp) return 0;
    }
    return 1;
}

// The field reads joint #1 for the two body shadows and holds separate
// joint pointers for the feet. Retain floor height and shadow scale.
void victor_shadow(Context *ctx, uint32_t owner, uint32_t joint, uint32_t feet) {
    int active = victor_active(ctx);
    int live_joint = victor_live(ctx, joint, 0x60);
    int live_owner = victor_live(ctx, owner, feet ? 0x18 : 0x210);
    if (!active || !live_joint || !live_owner) {
        return;
    }
    for (unsigned j = 0; j < (feet ? 1u : 2u) && visual.shadow_count < 32; ++j) {
        uint32_t slot = owner + (feet ? 8 : 0x208 + 4*j);
        uint32_t node = mem_read32(ctx, slot);
        if (!victor_live(ctx, node, 0x148)) continue;
        unsigned i = visual.shadow_count++;
        visual.shadows[i].node = node;
        visual.shadows[i].slot = slot;
        visual.shadows[i].type = mem_read32(ctx, node);
        visual.shadows[i].joint = joint;
        visual.shadows[i].actor = feet ? 0 : owner;
        visual.shadows[i].foot_actor = feet;
        visual.shadows[i].ready = 0;
    }
}

static int victor_shadow_object(uint32_t object) {
    for (unsigned i = 0; i < visual.shadow_count; ++i)
        if (visual.shadows[i].node + 0x38 == object) return 1;
    return 0;
}

static void victor_shadow_pose(Context *ctx, uint32_t actor) {
    uint32_t joints = mem_read32(ctx, actor + 0x44);
    unsigned count = mem_read32(ctx, actor + 0x4c) & 255;
    unsigned stride = mem_read32(ctx, actor + 0x50) & 65535;
    if (!joints || stride < 0x60) {
        return;
    }
    for (unsigned i = 0; i < visual.shadow_count; ++i) {
        uint32_t delta = visual.shadows[i].joint - joints;
        if (delta % stride || delta / stride >= count) continue;
        if (visual.shadows[i].actor && visual.shadows[i].actor != actor) continue;
        visual.shadows[i].ready = 1;
    }
}

// DllField+E0774 projects the first joint axis onto the ground. When
// a foot tips through vertical on a stair that projection reverses.
// Use the perpendicular of the lateral axis for the same heading on
// both passes. Only change the submitted, level foot-shadow matrix.
static void victor_foot_axis(Context *ctx, uint32_t joint, uint32_t matrix) {
    float c = vfp_from_s(mem_read32(ctx,joint+0x34));
    float s = -vfp_from_s(mem_read32(ctx,joint+0x54));
    float len2 = c*c+s*s;
    float m = vfp_from_s(mem_read32(ctx,matrix));
    float n = vfp_from_s(mem_read32(ctx,matrix+8));
    float scale2 = m*m+n*n;
    if (!(len2 > 0.25f && len2 < 2.f && scale2 > 0.f && scale2 < 16.f &&
          fabsf(vfp_from_s(mem_read32(ctx,matrix+32))+n) < 0.001f &&
          fabsf(vfp_from_s(mem_read32(ctx,matrix+40))-m) < 0.001f)) return;
    float scale = sqrtf(scale2/len2);
    mem_write32(ctx,matrix,vfp_to_s(ctx,c*scale));
    mem_write32(ctx,matrix+8,vfp_to_s(ctx,s*scale));
    mem_write32(ctx,matrix+32,vfp_to_s(ctx,-s*scale));
    mem_write32(ctx,matrix+40,vfp_to_s(ctx,c*scale));
}

// The player's 41- and 42-joint skeletons use the same shadow projection as
// the patrol rig, but its movement and facing are controlled separately.
static int victor_foot_joint(Context *ctx, uint32_t actor, uint32_t joint) {
    if (!victor_live(ctx, actor, 0x1a0)) return 0;
    uint32_t joints = mem_read32(ctx, actor+0x44);
    uint32_t stride = mem_read32(ctx, actor+0x50) & 65535;
    if (!joints || joint < joints || stride < 0x60 || (joint-joints)%stride) return 0;
    uint32_t index = (joint-joints)/stride;
    if (victor_walker(ctx, actor)) return index < 28;
    uint32_t rig = mem_read32(ctx, actor+0x4c) & 65535;
    return (rig == 0x0229u || rig == 0x022au) &&
           (mem_read32(ctx, actor+0x144) & 0x400u) && (index == 5 || index == 9);
}

void victor_rigid(Context *ctx, uint32_t object, uint32_t matrix) {
    int extra = visual.last != visual.start;
    if (!visual.shadow_count || !victor_active(ctx) ||
        visual.last != victor_now(ctx) || !victor_live(ctx, matrix, 48)) return;
    for (unsigned i = 0; i < visual.shadow_count; ++i) {
        uint32_t node = visual.shadows[i].node, slot = visual.shadows[i].slot;
        uint32_t joint = visual.shadows[i].joint;
        if (object != node + 0x38 ||
            !victor_live(ctx, node, 0x148) || mem_read32(ctx, node) != visual.shadows[i].type ||
            !victor_live(ctx, slot, 16) || mem_read32(ctx, slot) != node ||
            (!visual.shadows[i].actor && mem_read32(ctx, slot + 12) != joint) ||
            !victor_live(ctx, joint, 0x60)) continue;
        // Keep the same axis when a walk clip stops. DllField+E0688
        // still supplies the owner of the idle foot joints.
        uint32_t a = visual.shadows[i].foot_actor;
        int seeked = 0;
        for (unsigned j = 0; j < visual.seek_count; ++j)
            if (visual.seeked[j] == a) seeked = 1;
        if (a && !seeked && !visual.demo && victor_foot_joint(ctx, a, joint))
            victor_foot_axis(ctx, joint, matrix);
        if (!extra || !visual.shadows[i].ready) break;
        mem_write32(ctx, matrix + 12, mem_read32(ctx, joint + 0x3c));
        mem_write32(ctx, matrix + 44, mem_read32(ctx, joint + 0x5c));
        break;
    }
}

// Roller Skates replace the rigid foot shadows (0048D4FC) with skinned
// shadows drawn through 0048D3B8. The game refreshes their palette source
// matrix only on logic ticks; on an extra draw it still holds the previous
// logic pose while the foot joints have already been resampled. Refresh the
// matched foot shadow palette from the live joint before the skin draw.
typedef struct {
    uint32_t source;
    uint32_t epoch;
    uint32_t tls;
    uint32_t peer;
    uint64_t tick;
    uint64_t pres_tick;
    unsigned changed;
    unsigned shadow;
    unsigned pres_valid;
    uint32_t words[12];
    uint32_t prev[12];
    uint32_t pres[12];
    uint32_t prev_pres[12];
} VictorSkinTrack;

// The camera follow path already runs at both ticks, but free-roaming actors
// (Roller Skates) refresh their world, rigid and skin matrices only on logic
// ticks. Present each logic draw at the midpoint of the last two logic
// transforms and each extra draw at the live endpoint, so fast movement
// divides into equal host-frame steps instead of 2x/0 stutter.
void victor_present_matrix(Context *ctx, unsigned kind, uint32_t object, uint32_t matrix) {
    if (!victor_active(ctx) || !victor_live(ctx, matrix, 48) ||
        visual.last != victor_now(ctx)) return;
    int extra = visual.last != visual.start;
    if (kind == 1) {
        // Scene graph view matrices (object+0xbc) can be refreshed only on
        // logic ticks during scripted/cutscene shots. Present their midpoint
        // on logic draws and the endpoint on the extra draw. When the live
        // view already refreshes on the extra draw, pass it through untouched.
        typedef struct {
            uint32_t matrix, object, epoch, tls;
            uint64_t tick, ltick;
            unsigned midvalid, refreshed, skip, has_extra;
            uint32_t prevm[12], curm[12], midv[12];
            float prev[3], cur[3], extra[3];
        } VictorViewTrack;
        static _Thread_local VictorViewTrack views[128];
        uint32_t rawm[12];
        for (unsigned j = 0; j < 12; ++j) rawm[j] = mem_read32(ctx, matrix + 4*j);
        float raw[3] = {
            vfp_from_s(rawm[3]), vfp_from_s(rawm[7]), vfp_from_s(rawm[11])
        };
        uint32_t epoch = mem_read32(ctx, 0x01F00120u), tls = (uint32_t)ctx->tls;
        uint64_t now = victor_now(ctx);
        unsigned ti = 128, empty = 128;
        for (unsigned i = 0; i < 128; ++i) {
            if (views[i].matrix == matrix && views[i].object == object &&
                views[i].epoch == epoch && views[i].tls == tls) { ti = i; break; }
            if (!views[i].matrix && empty == 128) empty = i;
        }
        if (ti == 128) {
            ti = empty < 128 ? empty : (unsigned)((epoch + now) % 128u);
            VictorViewTrack *t = &views[ti];
            t->matrix = matrix; t->object = object;
            t->epoch = epoch; t->tls = tls; t->tick = now; t->ltick = visual.logic_tick;
            t->midvalid = 0; t->refreshed = 0; t->skip = 0; t->has_extra = 0;
            for (unsigned j = 0; j < 3; ++j) t->prev[j] = t->cur[j] = raw[j];
            for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j] = rawm[j];
            return;
        }
        VictorViewTrack *t = &views[ti];
        if (now < t->tick || now - t->tick > 268111856ull / 12u) {
            t->tick = now; t->ltick = visual.logic_tick;
            t->midvalid = 0; t->refreshed = 0; t->skip = 0; t->has_extra = 0;
            for (unsigned j = 0; j < 3; ++j) t->prev[j] = t->cur[j] = raw[j];
            for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j] = rawm[j];
            return;
        }
        if (extra) {
            int was_mid = t->midvalid;
            for (unsigned j = 0; j < 12 && was_mid; ++j)
                if (rawm[j] != t->midv[j]) was_mid = 0;
            if (was_mid) {
                for (unsigned j = 0; j < 12; ++j) {
                    rawm[j] = t->curm[j];
                    mem_write32(ctx, matrix + 4*j, rawm[j]);
                }
                for (unsigned j = 0; j < 3; ++j)
                    raw[j] = vfp_from_s(rawm[3 + 4*j]);
            }
            int refresh = 0;
            for (unsigned j = 0; j < 12; ++j) {
                if (rawm[j] == t->curm[j]) continue;
                float a = vfp_from_s(rawm[j]), b = vfp_from_s(t->curm[j]);
                float d = a - b; if (d < 0.f) d = -d;
                if ((j == 3 || j == 7 || j == 11) ? d > 0.005f : d > 0.0001f) {
                    refresh = 1; break;
                }
            }
            t->refreshed = refresh ? 1 : 0;
            for (unsigned j = 0; j < 3; ++j) t->extra[j] = raw[j];
            t->has_extra = 1;
            t->midvalid = 0; t->skip = 0;
            return;
        }
        if (now != t->tick) {
            /* A logic draw was dropped (submitted but never swapped), so
               this track never saw it: prev is two logic ticks stale and
               midpointing prev..cur rewinds the view. Rebase cur on what
               the intervening extra actually presented, then midpoint
               extra..raw as if no frame had been lost. */
            if (t->ltick && visual.logic_tick > t->ltick &&
                visual.logic_tick - t->ltick > 2 && t->has_extra) {
                for (unsigned j = 0; j < 3; ++j) t->cur[j] = t->extra[j];
                t->refreshed = 0;
            }
            float d[3] = {raw[0]-t->cur[0], raw[1]-t->cur[1], raw[2]-t->cur[2]};
            int moved = (d[0] > 0.0001f || d[0] < -0.0001f) ||
                        (d[1] > 0.0001f || d[1] < -0.0001f) ||
                        (d[2] > 0.0001f || d[2] < -0.0001f);
            float rmax = 0.f;
            for (unsigned j = 0; j < 12; ++j) {
                if (j == 3 || j == 7 || j == 11) continue;
                float a = vfp_from_s(rawm[j]), b = vfp_from_s(t->curm[j]);
                float dr = a - b; if (dr < 0.f) dr = -dr;
                if (dr > rmax) rmax = dr;
            }
            if (rmax > 0.00001f) moved = 1;
            int sane = d[0] > -32.f && d[0] < 32.f && d[1] > -32.f && d[1] < 32.f &&
                       d[2] > -32.f && d[2] < 32.f && rmax < 0.25f;
            if (moved && sane && t->refreshed) {
                for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j];
                for (unsigned j = 0; j < 3; ++j) t->prev[j] = t->cur[j];
                for (unsigned j = 0; j < 3; ++j) t->cur[j] = raw[j];
                for (unsigned j = 0; j < 12; ++j) t->curm[j] = rawm[j];
                t->tick = now; t->ltick = visual.logic_tick; t->has_extra = 0;
                t->refreshed = 0; t->midvalid = 0; t->skip = 0;
                return;
            }
            if (moved && sane) {
                for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j];
                for (unsigned j = 0; j < 3; ++j) t->prev[j] = t->cur[j];
                for (unsigned j = 0; j < 3; ++j) t->cur[j] = raw[j];
                for (unsigned j = 0; j < 12; ++j) t->curm[j] = rawm[j];
                t->tick = now; t->refreshed = 0; t->skip = 0;
                for (unsigned j = 0; j < 12; ++j) {
                    float a = vfp_from_s(t->prevm[j]), b = vfp_from_s(t->curm[j]);
                    t->midv[j] = vfp_to_s(ctx, 0.5f * (a + b));
                    mem_write32(ctx, matrix + 4*j, t->midv[j]);
                }
                t->midvalid = 1;
                return;
            }
            for (unsigned j = 0; j < 3; ++j) t->prev[j] = t->cur[j] = raw[j];
            for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j] = rawm[j];
            t->tick = now; t->ltick = visual.logic_tick; t->has_extra = 0;
            t->refreshed = 0; t->midvalid = 0; t->skip = 0;
            return;
        }
        return;
    }
    typedef struct {
        uint32_t matrix, object, epoch, tls;
        unsigned kind, midvalid, midmask, has_extra, skip, skipmask, refreshed;
        uint64_t tick, ltick;
        uint32_t curw[3], midw[3], curm[12], prevm[12];
        float prev[3], cur[3], extra[3];
    } VictorMatrixTrack;
    enum { VICTOR_MT_CAP = 2048, VICTOR_MT_MASK = VICTOR_MT_CAP - 1 };
    static _Thread_local VictorMatrixTrack tracks[VICTOR_MT_CAP];
    static _Thread_local struct {
        uint64_t tick;
        uint32_t epoch, tls;
        unsigned count;
        unsigned idx[64];
    } root_list;
    typedef struct {
        uint32_t matrix, epoch, tls;
        unsigned kind, valid, midmask;
        uint32_t curw[3], midw[3];
    } VictorMatrixWritten;
    static _Thread_local VictorMatrixWritten written[VICTOR_MT_CAP];
    static _Thread_local unsigned next_track, next_written;
    uint32_t rawm[12];
    for (unsigned j = 0; j < 12; ++j) rawm[j] = mem_read32(ctx, matrix + 4*j);
    uint32_t raww[3] = { rawm[3], rawm[7], rawm[11] };
    float raw[3] = {
        vfp_from_s(raww[0]), vfp_from_s(raww[1]), vfp_from_s(raww[2])
    };
    uint32_t epoch = mem_read32(ctx, 0x01F00120u), tls = (uint32_t)ctx->tls;
    uint64_t now = victor_now(ctx);
    const uint64_t stale_dt = 268111856ull / 12u;
    if (root_list.tick != now || root_list.epoch != epoch || root_list.tls != tls) {
        root_list.tick = now; root_list.epoch = epoch; root_list.tls = tls;
        root_list.count = 0;
    }
    // Several scene objects can share one live matrix buffer. Restore the
    // endpoint written by the previous midpoint before another object reads it.
    unsigned wh = ((matrix >> 2) ^ (kind * 0x9e3779b9u)) & VICTOR_MT_MASK;
    for (unsigned p = 0; p < 64; ++p) {
        unsigned i = (wh + p) & VICTOR_MT_MASK;
        VictorMatrixWritten *w = &written[i];
        if (!w->matrix) break;
        if (w->matrix != matrix || w->kind != kind || w->epoch != epoch || w->tls != tls) continue;
        if (w->valid) {
            int same = 1;
            for (unsigned j = 0; j < 3; ++j)
                if ((w->midmask & (1u << j)) && raww[j] != w->midw[j]) same = 0;
            if (same) {
                for (unsigned j = 0; j < 3; ++j) {
                    if (!(w->midmask & (1u << j))) continue;
                    raww[j] = w->curw[j];
                    rawm[3 + 4*j] = raww[j];
                    raw[j] = vfp_from_s(raww[j]);
                    mem_write32(ctx, matrix + 12 + 16*j, raww[j]);
                }
            }
            w->valid = 0;
        }
        break;
    }
    unsigned th = ((matrix >> 2) ^ (object >> 1) ^ (kind * 0x9e3779b9u)) & VICTOR_MT_MASK;
    unsigned ti = VICTOR_MT_CAP, empty = VICTOR_MT_CAP, stale = VICTOR_MT_CAP;
    for (unsigned p = 0; p < 64; ++p) {
        unsigned i = (th + p) & VICTOR_MT_MASK;
        VictorMatrixTrack *cand = &tracks[i];
        if (!cand->matrix) { empty = i; break; }
        if (cand->matrix == matrix && cand->object == object &&
            cand->kind == kind && cand->epoch == epoch && cand->tls == tls) {
            ti = i; break;
        }
        if (stale == VICTOR_MT_CAP &&
            (cand->epoch != epoch || cand->tls != tls ||
             now < cand->tick || now - cand->tick > stale_dt)) {
            stale = i;
        }
    }
    if (ti == VICTOR_MT_CAP) {
        ti = empty < VICTOR_MT_CAP ? empty : stale;
        if (ti == VICTOR_MT_CAP) {
            /* Zone streaming churns hundreds of tracks per frame; a
               round-robin victim can evict a live one, whose next
               present then re-initializes from raw (streaming
               garbage). Prefer the least recently presented slot in
               the probe window instead. */
            uint64_t oldest = ~0ull;
            for (unsigned p = 0; p < 64; ++p) {
                unsigned i = (th + p) & VICTOR_MT_MASK;
                if (tracks[i].matrix && tracks[i].tick < oldest) {
                    oldest = tracks[i].tick; ti = i;
                }
            }
            if (ti == VICTOR_MT_CAP) ti = (th + (next_track++ & 63)) & VICTOR_MT_MASK;
        }
        VictorMatrixTrack *t = &tracks[ti];
        t->matrix = matrix; t->object = object; t->kind = kind;
        t->epoch = epoch; t->tls = tls; t->tick = now; t->ltick = visual.logic_tick;
        t->midvalid = 0;
        t->midmask = 0; t->has_extra = 0; t->skip = 0; t->skipmask = 0; t->refreshed = 0;
        for (unsigned j = 0; j < 3; ++j)
            t->prev[j] = t->cur[j] = raw[j], t->curw[j] = raww[j];
        for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j] = rawm[j];
        return;
    }
    VictorMatrixTrack *t = &tracks[ti];
    float stale_delta[3] = {t->cur[0]-t->prev[0], t->cur[1]-t->prev[1],
                            t->cur[2]-t->prev[2]};
    if (now < t->tick || now - t->tick > stale_dt) {
        t->tick = now; t->ltick = visual.logic_tick;
        t->midvalid = 0; t->midmask = 0; t->has_extra = 0;
        t->skip = 0; t->skipmask = 0; t->refreshed = 0;
        for (unsigned j = 0; j < 3; ++j)
            t->prev[j] = t->cur[j] = raw[j], t->curw[j] = raww[j];
        for (unsigned j = 0; j < 12; ++j) t->prevm[j] = t->curm[j] = rawm[j];
        // A shadow can disappear for several culled draws while its owner keeps
        // moving. Its first sample after that gap still has to receive the
        // owner's midpoint shift; returning raw here snaps it a full step back.
        if (kind == 4 && victor_shadow_object(object)) {
            unsigned best = VICTOR_MT_CAP;
            float bestd = 1e9f;
            for (unsigned ri = 0; ri < root_list.count; ++ri) {
                unsigned i = root_list.idx[ri];
                VictorMatrixTrack *r = &tracks[i];
                if (!r->matrix || r->kind != 2 || r->epoch != epoch ||
                    r->tls != tls || r->tick != now || !r->midvalid) continue;
                float dx = raw[0] - r->cur[0], dz = raw[2] - r->cur[2];
                float dist = dx*dx + dz*dz;
                if (dist < bestd) { bestd = dist; best = i; }
            }
            if (best < VICTOR_MT_CAP && bestd < 1024.f) {
                VictorMatrixTrack *r = &tracks[best];
                unsigned midmask = r->midmask;
                for (unsigned j = 0; j < 3; ++j) {
                    if (!(midmask & (1u << j))) continue;
                    /* Culled while stationary, then a walk starts: raw is
                       already the first moved sample, shifting lands on
                       the previous position (one-frame lag + catch-up). */
                    if (stale_delta[j] > -0.005f && stale_delta[j] < 0.005f) {
                        midmask &= ~(1u << j); continue;
                    }
                    float rp = r->prev[j], rc = r->cur[j];
                    float cand = raw[j] + 0.5f * (rp - rc);
                    if (raw[j] - rp > -0.02f && raw[j] - rp < 0.02f &&
                        (rc - rp > 0.02f || rc - rp < -0.02f))
                        cand = 0.5f * (rp + rc) + (raw[j] - rp);
                    t->midw[j] = vfp_to_s(ctx, cand);
                    mem_write32(ctx, matrix + 12 + 16*j, t->midw[j]);
                }
                t->midmask = midmask;
                t->midvalid = midmask != 0;
                if (t->midvalid) {
                    unsigned wi = VICTOR_MT_CAP, wempty = VICTOR_MT_CAP, wstale = VICTOR_MT_CAP;
                    for (unsigned p = 0; p < 64; ++p) {
                        unsigned i = (wh + p) & VICTOR_MT_MASK;
                        VictorMatrixWritten *w = &written[i];
                        if (!w->matrix) { wempty = i; break; }
                        if (w->matrix == matrix && w->kind == kind &&
                            w->epoch == epoch && w->tls == tls) { wi = i; break; }
                        if (wstale == VICTOR_MT_CAP && (!w->valid || w->epoch != epoch || w->tls != tls)) wstale = i;
                    }
                    if (wi == VICTOR_MT_CAP) {
                        wi = wempty < VICTOR_MT_CAP ? wempty : (wstale < VICTOR_MT_CAP ? wstale : ((wh + (next_written++ & 63)) & VICTOR_MT_MASK));
                        written[wi] = (VictorMatrixWritten){.matrix=matrix, .epoch=epoch, .tls=tls, .kind=kind};
                    }
                    for (unsigned j = 0; j < 3; ++j)
                        written[wi].curw[j] = t->curw[j], written[wi].midw[j] = t->midw[j];
                    written[wi].midmask = midmask;
                    written[wi].valid = 1;
                }
            }
        }
        return;
    }
    if (extra) {
        // Restore the live endpoint after a logic midpoint was presented.
        int was_mid = t->midvalid;
        for (unsigned j = 0; j < 3 && was_mid; ++j)
            if ((t->midmask & (1u << j)) && raww[j] != t->midw[j]) was_mid = 0;
        if (was_mid) {
            for (unsigned j = 0; j < 3; ++j) {
                if (!(t->midmask & (1u << j))) continue;
                rawm[3 + 4*j] = raww[j] = t->curw[j];
                raw[j] = vfp_from_s(raww[j]);
                mem_write32(ctx, matrix + 12 + 16*j, raww[j]);
            }
        }
        int refresh = 0;
        for (unsigned j = 0; j < 12; ++j) {
            if (rawm[j] == t->curm[j]) continue;
            float a = vfp_from_s(rawm[j]), b = vfp_from_s(t->curm[j]);
            float d = a - b; if (d < 0.f) d = -d;
            if ((j == 3 || j == 7 || j == 11) ? d > 0.005f : d > 0.0001f) {
                refresh = 1; break;
            }
        }
        /* Euler-wrap interpolation can produce a wildly twisted joint pose
           between integer clip phases; only the extra pass samples it.
           If this extra rotation deviates far from the last logic pose
           while logic-to-logic rotation barely changed, it is such a
           wrap artifact: keep the last logic rotation, take only the
           extra translation. Legit fast swings move logic-to-logic too. */
        if (kind == 3) {
            float dev = 0.f, devp = 0.f, hist = 0.f;
            for (unsigned j = 0; j < 12; ++j) {
                if (j == 3 || j == 7 || j == 11) continue;
                float a = vfp_from_s(rawm[j]), b = vfp_from_s(t->curm[j]);
                float c = vfp_from_s(t->prevm[j]);
                float d1 = a - b; if (d1 < 0.f) d1 = -d1;
                if (d1 > dev) dev = d1;
                float d3 = a - c; if (d3 < 0.f) d3 = -d3;
                if (d3 > devp) devp = d3;
                float d2 = b - c; if (d2 < 0.f) d2 = -d2;
                if (d2 > hist) hist = d2;
            }
            /* A wrap artifact sits far from BOTH logic endpoints while the
               endpoints are close to each other. A legit interpolation
               between fast-moving endpoints is near the segment between
               them (dev ~ hist/2 = 0.5*hist). Dump data: twists measure
               dmin/hist ~1.3 (fast joint, hist already large) to >>1
               (slow joint); legit samples ~0.5. Require dmin > 1.15*hist:
               the old hist<0.5*dmin form (ratio >2) missed every
               fast-joint twist. */
            float dmin = dev < devp ? dev : devp;
            if (dmin > 0.35f && dmin > 1.15f * hist) {
                for (unsigned j = 0; j < 12; ++j) {
                    if (j == 3 || j == 7 || j == 11) continue;
                    rawm[j] = t->curm[j];
                    mem_write32(ctx, matrix + 4*j, t->curm[j]);
                }
            }
        }
        for (unsigned j = 0; j < 3; ++j) t->extra[j] = raw[j];
        t->has_extra = 1;
        t->refreshed = (kind == 3 || kind == 4) ? refresh : 0;
        t->midvalid = 0; t->midmask = 0; t->skip = 0; t->skipmask = 0;
        return;
    }
    /* Dropped swap: a logic draw ran but was never presented, so this
       track never saw it and prev is two logic ticks stale; midpointing
       prev..cur rewinds by half a step, then catches up in one jump.
       Rebase cur on what the intervening extra actually presented. */
    if (!extra && t->ltick && visual.logic_tick > t->ltick &&
        visual.logic_tick - t->ltick > 2 && t->has_extra) {
        for (unsigned j = 0; j < 3; ++j) {
            t->cur[j] = t->extra[j];
            t->curw[j] = vfp_to_s(ctx, t->extra[j]);
        }
    }
    /* Snapshot pre-update state for the walk-start and dropped-swap rules:
       prev_delta is the previous logic tick's delta per axis; had_extra/exv
       remember what the intervening extra draw presented. */
    float prev_delta[3] = {t->cur[0]-t->prev[0], t->cur[1]-t->prev[1],
                           t->cur[2]-t->prev[2]};
    int had_extra = t->has_extra;
    float exv[3] = {t->extra[0], t->extra[1], t->extra[2]};
    if (now != t->tick) {
        float d[3] = {raw[0]-t->cur[0], raw[1]-t->cur[1], raw[2]-t->cur[2]};
        int moved = (d[0] > 0.0001f || d[0] < -0.0001f) ||
                    (d[1] > 0.0001f || d[1] < -0.0001f) ||
                    (d[2] > 0.0001f || d[2] < -0.0001f);
        int sane = d[0] > -32.f && d[0] < 32.f && d[1] > -32.f && d[1] < 32.f &&
                   d[2] > -32.f && d[2] < 32.f;
        // Detect already-half-stepped axes independently so mixed-rate movement
        // (e.g. stairs where XZ half-steps at 60 Hz while Y steps at 30 Hz)
        // midpoints only the 30 Hz axis instead of flip-flopping all 3.
        unsigned skipmask = 0;
        if (moved && sane && t->has_extra) {
            for (unsigned j = 0; j < 3; ++j) {
                float dj = d[j];
                if (dj > 0.005f || dj < -0.005f) {
                    float ej = t->extra[j] - t->cur[j];
                    float ratio = ej / dj;
                    if (ratio > 0.25f && ratio < 2.5f) skipmask |= (1u << j);
                }
            }
        }
        // Match dynamic 60 Hz skin/rigid matrices directly against any nearby
        // world root that was actually midpointed on this logic tick.
        // Respect already-half-stepped axes so walk/run skins and rigid roots
        // are never double-shifted; for skins (kind == 3), only override
        // skipmask on an axis whose own delta clearly exceeds the root's delta
        // (local bone swing like skating clip 16.00).
        unsigned best = VICTOR_MT_CAP;
        float bestd = 1e9f;
        if (((kind == 3 && t->refreshed) || kind == 4) && moved && sane) {
            for (unsigned ri = 0; ri < root_list.count; ++ri) {
                unsigned i = root_list.idx[ri];
                VictorMatrixTrack *r = &tracks[i];
                if (!r->matrix || r->kind != 2 || r->epoch != epoch ||
                    r->tls != tls || r->tick != now || !r->midvalid) continue;
                float dx = raw[0] - r->cur[0], dz = raw[2] - r->cur[2];
                float dist = dx*dx + dz*dz;
                if (dist < bestd) { bestd = dist; best = i; }
            }
        }
        if (best < VICTOR_MT_CAP && bestd < 1024.f) {
            for (unsigned j = 0; j < 3; ++j) {
                t->prev[j] = t->cur[j];
                t->cur[j] = raw[j], t->curw[j] = raww[j];
            }
            for (unsigned j = 0; j < 12; ++j)
                t->prevm[j] = t->curm[j], t->curm[j] = rawm[j];
            t->tick = now; t->ltick = visual.logic_tick;
            t->has_extra = 0; t->skip = 0; t->skipmask = 0; t->refreshed = 0;
            VictorMatrixTrack *r = &tracks[best];
            unsigned midmask = r->midmask & ~skipmask;
            if (kind == 3) {
                for (unsigned j = 0; j < 3; ++j) {
                    if (!(r->midmask & (1u << j))) continue;
                    float rd = r->cur[j] - r->prev[j]; if (rd < 0.f) rd = -rd;
                    float td = d[j]; if (td < 0.f) td = -td;
                    if (rd > 5.0f && td > 1.35f * rd) midmask |= (1u << j);
                }
            }
            for (unsigned j = 0; j < 3; ++j) {
                float rp = r->prev[j], rc = r->cur[j];
                float rd = rc - rp; if (rd < 0.f) rd = -rd;
                float td = d[j]; if (td < 0.f) td = -td;
                if (!(midmask & (1u << j))) {
                    /* Clip seek on an axis the root did not midpoint
                       (e.g. Y while the root turns in XZ): the skin's
                       own delta dominates while the root is still.
                       This loop used to skip such axes, presenting the
                       raw seek pose (foot y teleports +11 in one frame
                       at every turn). Midpoint the seek here too; the
                       walk-start skip does not apply - a >4-unit delta
                       after a stationary tick is a teleport, not a
                       first walk step. */
                    if ((skipmask & (1u << j)) || !(td > 2.f * rd + 4.f)) continue;
                    midmask |= (1u << j);
                    float cand = 0.5f * (t->prev[j] + t->cur[j]) +
                                 (raw[j] - t->cur[j]);
                    if (had_extra && exv[j] - cand > -0.02f && exv[j] - cand < 0.02f) {
                        midmask &= ~(1u << j); continue;
                    }
                    t->midw[j] = vfp_to_s(ctx, cand);
                    mem_write32(ctx, matrix + 12 + 16*j, t->midw[j]);
                    continue;
                }
                /* Turnaround: this raw still holds the root's PREVIOUS
                   endpoint (foot shadow updates a tick after the root at
                   a direction reversal). Shifting it by the root delta
                   presents it a full step behind; present the root
                   midpoint plus this axis's stale offset instead. */
                float cand = raw[j] + 0.5f * (rp - rc);
                if (raw[j] - rp > -0.02f && raw[j] - rp < 0.02f &&
                    (rc - rp > 0.02f || rc - rp < -0.02f))
                    cand = 0.5f * (rp + rc) + (raw[j] - rp);
                else if (td > 2.f * rd + 4.f) {
                    /* Clip seek (cue-driven turn segment): the game
                       teleports this skin's pose on a logic tick while
                       the root barely moves. Root-shifting presents the
                       raw seek pose (one-frame snap-back), and the
                       root-match RETURN pre-empts the final-midpoint
                       smoothing below. When this axis's own delta
                       dominates the root's, present the own midpoint
                       instead: the seek then spreads over two host
                       frames (halfway now, seek pose next extra). */
                    cand = 0.5f * (t->prev[j] + t->cur[j]) +
                           (raw[j] - t->cur[j]);
                }
                /* Walk start: this axis was stationary last tick, so the
                   raw here is already the first moved sample; root-shifting
                   it lands on the previous position (one-frame lag, then a
                   double-step catch-up). Present raw instead. */
                if (prev_delta[j] > -0.005f && prev_delta[j] < 0.005f) {
                    midmask &= ~(1u << j); continue;
                }
                /* Dropped swap: a draw ran present logic but was never
                   presented, so the extra after it already showed this
                   midpoint value. Shifting again duplicates that frame;
                   show the endpoint instead. */
                if (had_extra && exv[j] - cand > -0.02f && exv[j] - cand < 0.02f) {
                    midmask &= ~(1u << j); continue;
                }
                t->midw[j] = vfp_to_s(ctx, cand);
                mem_write32(ctx, matrix + 12 + 16*j, t->midw[j]);
            }
            t->midmask = midmask;
            t->midvalid = midmask != 0;
            if (t->midvalid) {
                unsigned wi = VICTOR_MT_CAP, wempty = VICTOR_MT_CAP, wstale = VICTOR_MT_CAP;
                for (unsigned p = 0; p < 64; ++p) {
                    unsigned i = (wh + p) & VICTOR_MT_MASK;
                    VictorMatrixWritten *w = &written[i];
                    if (!w->matrix) { wempty = i; break; }
                    if (w->matrix == matrix && w->kind == kind &&
                        w->epoch == epoch && w->tls == tls) { wi = i; break; }
                    if (wstale == VICTOR_MT_CAP && (!w->valid || w->epoch != epoch || w->tls != tls)) wstale = i;
                }
                if (wi == VICTOR_MT_CAP) {
                    wi = wempty < VICTOR_MT_CAP ? wempty : (wstale < VICTOR_MT_CAP ? wstale : ((wh + (next_written++ & 63)) & VICTOR_MT_MASK));
                    written[wi] = (VictorMatrixWritten){.matrix=matrix, .epoch=epoch, .tls=tls, .kind=kind};
                }
                for (unsigned j = 0; j < 3; ++j)
                    written[wi].curw[j] = t->curw[j], written[wi].midw[j] = t->midw[j];
                written[wi].midmask = midmask;
                written[wi].valid = 1;
            }
            return;
        }
        if (moved && sane) {
            for (unsigned j = 0; j < 3; ++j) t->prev[j] = t->cur[j];
            for (unsigned j = 0; j < 3; ++j)
                t->cur[j] = raw[j], t->curw[j] = raww[j];
            for (unsigned j = 0; j < 12; ++j)
                t->prevm[j] = t->curm[j], t->curm[j] = rawm[j];
            t->tick = now; t->ltick = visual.logic_tick; t->has_extra = 0; t->refreshed = 0;
            t->skipmask = skipmask;
            t->skip = (skipmask == 7u) ? 1 : 0;
            if (t->skip) { t->midvalid = 0; t->midmask = 0; return; }
        } else {
            for (unsigned j = 0; j < 3; ++j)
                t->prev[j] = t->cur[j] = raw[j], t->curw[j] = raww[j];
            for (unsigned j = 0; j < 12; ++j)
                t->prevm[j] = t->curm[j], t->curm[j] = rawm[j];
            t->tick = now; t->ltick = visual.logic_tick;
            t->midvalid = 0; t->midmask = 0; t->has_extra = 0;
            t->skip = 0; t->skipmask = 0; t->refreshed = 0;
            return;
        }
        t->tick = now; t->ltick = visual.logic_tick;
    }
    if (t->skip) return;
    float d[3] = {t->cur[0]-t->prev[0], t->cur[1]-t->prev[1], t->cur[2]-t->prev[2]};
    unsigned midmask = 0;
    for (unsigned j = 0; j < 3; ++j) {
        if (t->skipmask & (1u << j)) continue;
        float thresh = (t->skipmask && (kind == 3 || kind == 4)) ? 0.25f : 0.0001f;
        if (!(d[j] > thresh || d[j] < -thresh)) continue;
        if (raw[j] - t->cur[j] > 0.02f || raw[j] - t->cur[j] < -0.02f) continue;
        /* Walk start (skins/rigids only; world roots midpoint correctly):
           axis was stationary last tick, raw is already the first moved
           sample, midpointing would present the previous position. */
        if (kind != 2 && prev_delta[j] > -0.005f && prev_delta[j] < 0.005f) continue;
        /* Dropped swap: the extra after the unpresented draw already showed
           this midpoint value; showing it again duplicates a frame. */
        if (had_extra) {
            float cand = t->cur[j] - 0.5f * d[j];
            if (cand - exv[j] > -0.02f && cand - exv[j] < 0.02f) continue;
        }
        midmask |= (1u << j);
    }
    if (!midmask) {
        t->midvalid = 0; t->midmask = 0;
        return;
    }
    for (unsigned j = 0; j < 3; ++j) {
        if (!(midmask & (1u << j))) continue;
        t->midw[j] = vfp_to_s(ctx, t->cur[j] - 0.5f*d[j]);
        mem_write32(ctx, matrix + 12 + 16*j, t->midw[j]);
    }
    t->midmask = midmask;
    t->midvalid = 1;
    if (kind == 2) {
        int seen = 0;
        for (unsigned ri = 0; ri < root_list.count; ++ri)
            if (root_list.idx[ri] == ti) { seen = 1; break; }
        if (!seen && root_list.count < 64) root_list.idx[root_list.count++] = ti;
    }
    unsigned wi = VICTOR_MT_CAP, wempty = VICTOR_MT_CAP, wstale = VICTOR_MT_CAP;
    for (unsigned p = 0; p < 64; ++p) {
        unsigned i = (wh + p) & VICTOR_MT_MASK;
        VictorMatrixWritten *w = &written[i];
        if (!w->matrix) { wempty = i; break; }
        if (w->matrix == matrix && w->kind == kind &&
            w->epoch == epoch && w->tls == tls) { wi = i; break; }
        if (wstale == VICTOR_MT_CAP && (!w->valid || w->epoch != epoch || w->tls != tls)) wstale = i;
    }
    if (wi == VICTOR_MT_CAP) {
        wi = wempty < VICTOR_MT_CAP ? wempty : (wstale < VICTOR_MT_CAP ? wstale : ((wh + (next_written++ & 63)) & VICTOR_MT_MASK));
        written[wi] = (VictorMatrixWritten){.matrix=matrix, .epoch=epoch, .tls=tls, .kind=kind};
    }
    for (unsigned j = 0; j < 3; ++j)
        written[wi].curw[j] = t->curw[j], written[wi].midw[j] = t->midw[j];
    written[wi].midmask = midmask;
    written[wi].valid = 1;
}

void victor_shadow_skin(Context *ctx, uint32_t object, uint32_t matrix) {
    int extra = visual.last != visual.start;
    int handled = 0;
    if (extra) victor_present_matrix(ctx, 3, object, matrix);

    if (victor_live(ctx, matrix, 48) && visual.shadow_count &&
        victor_active(ctx) && visual.last == victor_now(ctx)) {
        for (unsigned i = 0; i < visual.shadow_count; ++i) {
            uint32_t node = visual.shadows[i].node, slot = visual.shadows[i].slot;
            uint32_t joint = visual.shadows[i].joint;
            if (!visual.shadows[i].foot_actor || object != node + 0x38 ||
                !victor_live(ctx, node, 0x148) || mem_read32(ctx, node) != visual.shadows[i].type ||
                !victor_live(ctx, slot, 16) || mem_read32(ctx, slot) != node ||
                (!visual.shadows[i].actor && mem_read32(ctx, slot + 12) != joint) ||
                !victor_live(ctx, joint, 0x60)) continue;
            handled = 1;
            if (!extra || !visual.shadows[i].ready) break;
            /* Same euler-wrap guard as the skin extra pass: if the live
               joint rotation is wildly off the just-presented matrix
               rotation, it is a wrap artifact sampled between clip
               phases; keep the presented rotation, take the position. */
            {
                uint32_t keep[12];
                for (unsigned j = 0; j < 12; ++j) keep[j] = mem_read32(ctx, matrix + 4*j);
                for (unsigned j = 0; j < 12; ++j)
                    mem_write32(ctx, matrix + 4*j, mem_read32(ctx, joint + 0x30 + 4*j));
                float dev = 0.f;
                for (unsigned j = 0; j < 12; ++j) {
                    if (j == 3 || j == 7 || j == 11) continue;
                    float a = vfp_from_s(mem_read32(ctx, joint + 0x30 + 4*j));
                    float b = vfp_from_s(keep[j]);
                    float dd = a - b; if (dd < 0.f) dd = -dd;
                    if (dd > dev) dev = dd;
                }
                if (dev > 0.35f)
                    for (unsigned j = 0; j < 12; ++j) {
                        if (j == 3 || j == 7 || j == 11) continue;
                        mem_write32(ctx, matrix + 4*j, keep[j]);
                    }
            }
            break;
        }
    }
    if (handled || !victor_live(ctx, matrix, 48)) {
        if (!extra) victor_present_matrix(ctx, 3, object, matrix);
        return;
    }

    enum { VICTOR_ST_CAP = 2048, VICTOR_ST_MASK = VICTOR_ST_CAP - 1 };
    static _Thread_local VictorSkinTrack tracks[VICTOR_ST_CAP];
    static _Thread_local unsigned next_skin;
    uint32_t epoch = mem_read32(ctx, 0x01F00120u);
    uint32_t tls = (uint32_t)ctx->tls;
    uint64_t now = victor_now(ctx);
    const uint64_t stale_dt = 268111856ull / 12u;
    uint32_t cur[12];
    for (unsigned j = 0; j < 12; ++j) cur[j] = mem_read32(ctx, matrix + 4*j);

    unsigned sh = (matrix >> 2) & VICTOR_ST_MASK;
    unsigned ti = VICTOR_ST_CAP, empty = VICTOR_ST_CAP, stale = VICTOR_ST_CAP;
    for (unsigned p = 0; p < 64; ++p) {
        unsigned i = (sh + p) & VICTOR_ST_MASK;
        VictorSkinTrack *cand = &tracks[i];
        if (!cand->source) { empty = i; break; }
        if (cand->source == matrix) { ti = i; break; }
        if (stale == VICTOR_ST_CAP &&
            (cand->epoch != epoch || cand->tls != tls ||
             now < cand->tick || now - cand->tick > stale_dt)) {
            stale = i;
        }
    }
    if (ti == VICTOR_ST_CAP) {
        ti = empty < VICTOR_ST_CAP ? empty : (stale < VICTOR_ST_CAP ? stale : ((sh + (next_skin++ & 63)) & VICTOR_ST_MASK));
    }
    VictorSkinTrack *t = &tracks[ti];
    if (t->source != matrix || t->epoch != epoch || t->tls != tls ||
        now < t->tick || now - t->tick > stale_dt) {
        t->source = matrix;
        t->epoch = epoch;
        t->tls = tls;
        t->peer = 0;
        t->tick = now;
        t->pres_tick = now;
        t->changed = 0;
        t->shadow = 0;
        t->pres_valid = 1;
        for (unsigned j = 0; j < 12; ++j)
            t->words[j] = t->prev[j] = t->pres[j] = t->prev_pres[j] = cur[j];
        if (!extra) {
            victor_present_matrix(ctx, 3, object, matrix);
            for (unsigned j = 0; j < 12; ++j) t->pres[j] = t->prev_pres[j] = mem_read32(ctx, matrix + 4*j);
        }
        return;
    }
    if (now == t->tick) {
        if (!extra && !t->shadow) {
            victor_present_matrix(ctx, 3, object, matrix);
            for (unsigned j = 0; j < 12; ++j) t->pres[j] = mem_read32(ctx, matrix + 4*j);
            t->pres_tick = now;
        }
        return;
    }

    int same = 1;
    for (unsigned j = 0; j < 12; ++j) if (cur[j] != t->words[j]) { same = 0; break; }
    // Look up an already-linked source skin peer (hash lookup, O(1)).
    VictorSkinTrack *peer = 0;
    if (t->shadow && t->peer) {
        unsigned ph = (t->peer >> 2) & VICTOR_ST_MASK;
        for (unsigned s = 0; s < 64; ++s) {
            VictorSkinTrack *cand = &tracks[(ph + s) & VICTOR_ST_MASK];
            if (!cand->source) break;
            if (cand->source == t->peer) {
                if (cand->epoch == epoch && cand->tls == tls && !cand->shadow &&
                    victor_live(ctx, t->peer, 48)) {
                    peer = cand;
                }
                break;
            }
        }
        if (!peer) { t->shadow = 0; t->peer = 0; }
    }
    // On logic draws, keep a linked shadow synchronized with its peer's exact
    // final presented matrix so the shadow is never offset by a midpoint mismatch
    // or double-midpointed.
    if (!extra && peer && peer->pres_tick == now) {
        int eqw = 1, eqpr = peer->pres_valid;
        for (unsigned j = 0; j < 12; ++j) {
            if (cur[j] != peer->words[j]) eqw = 0;
            if (eqpr && cur[j] != peer->pres[j]) eqpr = 0;
        }
        if (eqw || eqpr) {
            uint32_t live[12];
            for (unsigned j = 0; j < 12; ++j) {
                /* Copy the peer's PRESENTED words, not its live buffer:
                   presentation may have midpointed a clip-seek pose,
                   and the shadow must match what was shown. */
                live[j] = (peer->pres_valid && peer->pres_tick == now) ?
                    peer->pres[j] : mem_read32(ctx, t->peer + 4*j);
                mem_write32(ctx, matrix + 4*j, live[j]);
                t->prev[j] = t->words[j];
                t->words[j] = live[j];
                t->prev_pres[j] = t->pres[j];
                t->pres[j] = live[j];
            }
            if (t->changed < 0xFFFFu) t->changed++;
            t->pres_valid = 1;
            t->tick = now;
            t->pres_tick = now;
            return;
        }
    }
    if (extra && (same || peer) && t->changed) {
        int copied = 0;
        uint32_t live[12];
        if (peer) {
            int ok = same;
            if (!ok && peer->pres_tick == now) {
                int eqp = 1, eqpp = peer->pres_valid, eqw = 1, eqpr = peer->pres_valid;
                for (unsigned j = 0; j < 12; ++j) {
                    if (cur[j] != peer->prev[j]) eqp = 0;
                    if (eqpp && cur[j] != peer->prev_pres[j]) eqpp = 0;
                    if (cur[j] != peer->words[j]) eqw = 0;
                    if (eqpr && cur[j] != peer->pres[j]) eqpr = 0;
                }
                if (eqp || eqpp || eqw || eqpr) ok = 1;
            }
            if (ok) {
                int diff = 0;
                for (unsigned j = 0; j < 12; ++j) {
                    live[j] = mem_read32(ctx, t->peer + 4*j);
                    if (live[j] != cur[j]) diff = 1;
                }
                if (diff) {
                    uint32_t pre[12];
                    for (unsigned j = 0; j < 12; ++j) pre[j] = cur[j];
                    for (unsigned j = 0; j < 12; ++j) {
                        mem_write32(ctx, matrix + 4*j, live[j]);
                        cur[j] = live[j];
                    }
                    /* Same wrap guard as the handled path: a peer live
                       joint sampled between clip phases can be wildly
                       twisted vs this shadow's own last logic pose. */
                    float dev = 0.f;
                    for (unsigned j = 0; j < 12; ++j) {
                        if (j == 3 || j == 7 || j == 11) continue;
                        float a = vfp_from_s(live[j]), b = vfp_from_s(pre[j]);
                        float dd = a - b; if (dd < 0.f) dd = -dd;
                        if (dd > dev) dev = dd;
                    }
                    if (dev > 0.35f) {
                        /* pre is this shadow's own game-raw extra matrix,
                           which can itself be the twisted sample. Restore
                           the peer's last PRESENTED logic rotation
                           instead (fall back to pre only if none). */
                        uint32_t *src = (peer && peer->pres_valid) ? peer->pres :
                                        (t->pres_valid ? t->pres : pre);
                        for (unsigned j = 0; j < 12; ++j) {
                            if (j == 3 || j == 7 || j == 11) continue;
                            mem_write32(ctx, matrix + 4*j, src[j]);
                            cur[j] = src[j];
                        }
                    }
                }
                copied = 1;
            } else {
                t->shadow = 0;
                t->peer = 0;
                peer = 0;
            }
        }
        if (!copied && same) {
            for (unsigned k = 0; k < VICTOR_ST_CAP; ++k) {
                VictorSkinTrack *p = &tracks[k];
                if (k == ti || !p->source || p->epoch != epoch || p->tls != tls ||
                    !p->changed || p->shadow || !victor_live(ctx, p->source, 48)) continue;
                int eqw = 1, eqp = 1, eqpr = p->pres_valid, eqpp = p->pres_valid;
                for (unsigned j = 0; j < 12; ++j) {
                    if (p->words[j] != cur[j]) eqw = 0;
                    if (p->prev[j] != cur[j]) eqp = 0;
                    if (eqpr && p->pres[j] != cur[j]) eqpr = 0;
                    if (eqpp && p->prev_pres[j] != cur[j]) eqpp = 0;
                }
                if (!eqw && !eqp && !eqpr && !eqpp) continue;
                int diff = 0;
                for (unsigned j = 0; j < 12; ++j) {
                    live[j] = mem_read32(ctx, p->source + 4*j);
                    if (live[j] != cur[j]) diff = 1;
                }
                if (!diff) continue;
                {
                    uint32_t pre[12];
                    for (unsigned j = 0; j < 12; ++j) pre[j] = cur[j];
                    for (unsigned j = 0; j < 12; ++j) {
                        mem_write32(ctx, matrix + 4*j, live[j]);
                        cur[j] = live[j];
                    }
                    float dev = 0.f;
                    for (unsigned j = 0; j < 12; ++j) {
                        if (j == 3 || j == 7 || j == 11) continue;
                        float a = vfp_from_s(live[j]), b = vfp_from_s(pre[j]);
                        float dd = a - b; if (dd < 0.f) dd = -dd;
                        if (dd > dev) dev = dd;
                    }
                    if (dev > 0.35f) {
                        /* Restore the peer's last PRESENTED logic
                           rotation (see peer-path guard above), not
                           this shadow's possibly-twisted raw sample. */
                        uint32_t *src = p->pres_valid ? p->pres :
                                        (t->pres_valid ? t->pres : pre);
                        for (unsigned j = 0; j < 12; ++j) {
                            if (j == 3 || j == 7 || j == 11) continue;
                            mem_write32(ctx, matrix + 4*j, src[j]);
                            cur[j] = src[j];
                        }
                    }
                }
                t->shadow = 1;
                t->peer = p->source;
                peer = p;
                break;
            }
        }
    }

    int changed = 0;
    for (unsigned j = 0; j < 12; ++j) if (cur[j] != t->words[j]) { changed = 1; break; }
    if (changed) {
        for (unsigned j = 0; j < 12; ++j) {
            t->prev[j] = t->words[j];
            t->words[j] = cur[j];
        }
        if (t->changed < 0xFFFFu) t->changed++;
    }
    t->tick = now;
    if (!extra) victor_present_matrix(ctx, 3, object, matrix);
    for (unsigned j = 0; j < 12; ++j) {
        t->prev_pres[j] = t->pres[j];
        t->pres[j] = mem_read32(ctx, matrix + 4*j);
    }
    t->pres_valid = 1;
    t->pres_tick = now;
}


// Standalone cast members bypass both field-model publishers. Record the
// actual one- or two-skin invocation, including its secondary mesh.
void victor_skin(Context *ctx, uint32_t actor, uint32_t arg, uint32_t second, uint32_t entry) {
    if (!victor_active(ctx) || visual.skin_count == 32 ||
        !victor_live(ctx, actor, 0x188)) return;
    uint32_t node = mem_read32(ctx, actor + 0x88);
    if (!victor_live(ctx, node, 4) || (second && !victor_live(ctx, second, 4))) return;
    unsigned i = visual.skin_count++;
    visual.skins[i].actor = actor;
    visual.skins[i].binding = mem_read32(ctx, actor + 0x44);
    visual.skins[i].arg = arg;
    visual.skins[i].node = node;
    visual.skins[i].type = mem_read32(ctx, node);
    visual.skins[i].second = second;
    visual.skins[i].second_type = second ? mem_read32(ctx, second) : 0;
    visual.skins[i].entry = entry;
}

static int victor_publish_skin(Context *call, uint32_t sp, uint32_t actor) {
    for (unsigned i = 0; i < visual.skin_count; ++i) {
        uint32_t node = visual.skins[i].node, second = visual.skins[i].second;
        if (visual.skins[i].actor != actor || !victor_live(call, actor, 0x188) ||
            mem_read32(call, actor + 0x44) != visual.skins[i].binding ||
            mem_read32(call, actor+0x88) != node ||
            !victor_live(call, node, 4) || mem_read32(call, node) != visual.skins[i].type ||
            (second && (!victor_live(call, second, 4) ||
                        mem_read32(call, second) != visual.skins[i].second_type))) continue;
        uint32_t entry = visual.skins[i].entry;
        if (victor_invoke(call, entry, actor, visual.skins[i].arg, second) != 0x0010E704u ||
            call->exit || call->r[13] != sp) return 0;
        victor_shadow_pose(call, actor);
    }
    return 1;
}

// The field player's Head, Bhair1..3, Lhair1..2 and Rhair1..2 attachment.
// Only accept the observed binding and solver layout, never an arbitrary
// child with the same number of joints.
static uint32_t victor_hair_parent(Context *ctx, uint32_t child) {
    if (!victor_live(ctx, child, 0xcc) ||
        (mem_read32(ctx, child+0x4c) & 65535) != 9 ||
        (mem_read32(ctx, child+0x50) & 65535) != 0x120 ||
        mem_read32(ctx, child+0x5c) != 4 || !(mem_read32(ctx, child+0xc8) & 255)) return 0;
    uint32_t parent = mem_read32(ctx, child+0xc0), bones = mem_read32(ctx, child+0x44);
    if (!victor_live(ctx, parent, 0x14c) || !victor_live(ctx, bones, 9*0x120) ||
        mem_read32(ctx, parent+0xe4) != child ||
        (mem_read32(ctx, parent+0x4c) & 65535) != 0x0229 ||
        !(mem_read32(ctx, parent+0x144) & 0x400) ||
        !(mem_read32(ctx, parent+0x148) & 1)) return 0;
    uint32_t root = mem_read32(ctx, parent+0x44);
    return victor_live(ctx, root, 25*0x120) &&
           mem_read32(ctx, bones+0xb4) == root+24*0x120 ? parent : 0;
}

// Save both +C8 (previous-tick pose checked by field idle logic and spring)
// and +30 (latest solved pose) before 003A7768/003A7954 clobber +C8.
void victor_hair_save(Context *ctx, uint32_t child) {
    visual.hair_child = 0;
    if (visual.sampling != 1 || visual.tls != ctx->tls || !victor_hair_parent(ctx, child)) return;
    uint32_t bones = mem_read32(ctx, child + 0x44);
    visual.hair_child = child;
    visual.hair_bones = bones;
    for (unsigned n = 0; n < 9; ++n) {
        uint32_t b = bones + n * 0x120;
        for (unsigned i = 0; i < 12; ++i) {
            visual.hair_saved[n][i] = mem_read32(ctx, b + 0xc8 + 4 * i);
            visual.hair_prev30[n][i] = mem_read32(ctx, b + 0x30 + 4 * i);
        }
    }
}

// 003A7954 saves each joint at +C8 before rebuilding its base pose at +30.
// Keep the solved shape in head space on the extra draw, and restore +C8 so
// the next logic tick sees the untouched prior spring pose and delta.
void victor_hair_pose(Context *ctx, uint32_t child) {
    if (visual.sampling != 1 || visual.tls != ctx->tls || !victor_hair_parent(ctx, child)) {
        visual.hair_child = 0;
        return;
    }
    uint32_t bones = mem_read32(ctx, child + 0x44);
    uint32_t head = bones + 0x120;
    int saved = visual.hair_child == child && visual.hair_bones == bones;
    if (saved) {
        for (unsigned n = 0; n < 9; ++n)
            for (unsigned i = 0; i < 12; ++i)
                mem_write32(ctx, bones + n * 0x120 + 0xc8 + 4 * i, visual.hair_saved[n][i]);
    }
    visual.hair_child = 0;
    float old[12], now[12], basis[9], delta[9];
    for (unsigned i=0; i<12; ++i) {
        old[i] = vfp_from_s(saved ? visual.hair_prev30[1][i] : mem_read32(ctx, head+0xc8+4*i));
        now[i] = vfp_from_s(mem_read32(ctx, head+0x30+4*i));
    }
    // Clip blending slightly scales the head axes. Use the actual inverse,
    // since treating them as orthonormal breaks the pose during turns.
    for (unsigned i=0; i<3; ++i) {
        const float *a = old + 4*((i+1)%3), *b = old + 4*((i+2)%3);
        basis[3*i]   = a[1]*b[2] - a[2]*b[1];
        basis[3*i+1] = a[2]*b[0] - a[0]*b[2];
        basis[3*i+2] = a[0]*b[1] - a[1]*b[0];
    }
    float det = old[0]*basis[0] + old[1]*basis[1] + old[2]*basis[2];
    if (!(det > 0.9f && det < 1.1f)) return;
    for (unsigned i=0; i<3; ++i) {
        float length2 = 0;
        for (unsigned j=0; j<3; ++j) {
            float dot = 0;
            for (unsigned k=0; k<3; ++k) dot += now[4*i+k]*basis[3*j+k];
            delta[3*i+j] = dot/det;
            length2 += delta[3*i+j]*delta[3*i+j];
        }
        if (!(length2 > 0.9f && length2 < 1.1f)) return;
    }
    for (unsigned n=1; n<=7; ++n) {
        uint32_t joint = head + n*0x120;
        for (unsigned col=0; col<4; ++col) {
            float v[3];
            for (unsigned k=0; k<3; ++k) {
                uint32_t src = saved ? visual.hair_prev30[n + 1][4 * k + col]
                                     : mem_read32(ctx, joint + 0xc8 + 4 * (4 * k + col));
                v[k] = vfp_from_s(src) - (col == 3 ? old[4*k+3] : 0.f);
            }
            for (unsigned i=0; i<3; ++i) {
                float value = col == 3 ? now[4*i+3] : 0.f;
                for (unsigned k=0; k<3; ++k) value += delta[3*i+k]*v[k];
                mem_write32(ctx, joint+0x30+4*(4*i+col), vfp_to_s(ctx, value));
            }
        }
    }
}

// A clip time that jumps discontinuously between logic advances was
// seeked (cue-driven turn segment). Record it for this logic tick.
void victor_note_seek(Context *ctx, uint32_t actor, uint32_t cur_bits) {
    if (visual.sampling || visual.tls != ctx->tls ||
        !victor_live(ctx, actor, 0x188)) return;
    float cur = vfp_from_s(cur_bits);
    if (!(cur >= 0.f && cur < 16777216.f)) return;
    unsigned slot = (actor * 2654435761u) >> 26;
    for (unsigned i = 0; i < 64; ++i) {
        unsigned s = (slot + i) & 63;
        if (!visual.seek_last[s].actor || visual.seek_last[s].epoch != visual.epoch) {
            visual.seek_last[s].actor = actor;
            visual.seek_last[s].epoch = visual.epoch;
            visual.seek_last[s].last = cur_bits;
            return;
        }
        if (visual.seek_last[s].actor == actor) {
            float prev = vfp_from_s(visual.seek_last[s].last);
            visual.seek_last[s].last = cur_bits;
            if ((cur < prev - 0.01f || cur > prev + 2.01f) &&
                visual.seek_count < 32) {
                for (unsigned j = 0; j < visual.seek_count; ++j)
                    if (visual.seeked[j] == actor) return;
                visual.seeked[visual.seek_count++] = actor;
            }
            return;
        }
    }
}

static int victor_has_wrap_owner(uint32_t actor) {
    for (unsigned i = 0; i < visual.wrap_owner_count; ++i)
        if (visual.wrap_owners[i] == actor) return 1;
    return 0;
}

void victor_wrap_caller(Context *ctx, uint32_t actor, uint32_t caller) {
    uint32_t field = VICTOR_FIELD;
    int wraps = caller == 0x0034EE7Cu ||
                (visual.field_seen && field && caller == field + 0x7BB80u);
    if (visual.sampling || !wraps || !victor_active(ctx) ||
        visual.wrap_owner_count >= 32 || victor_has_wrap_owner(actor)) return;
    visual.wrap_owners[visual.wrap_owner_count++] = actor;
}

// When an extra draw lands on a looping clip's end frame for an actor driven
// by f_0034EDD8 (0034EE7C) or DllField+0x7BB80, the caller's wrap callback did
// not run. Defer that callback to the start of the next logic advance so the
// loop advances straight to +step instead of repeating frame 0.
void victor_note_wrap(Context *ctx, uint32_t actor, uint32_t cur_bits, uint32_t step_bits) {
    if (visual.sampling != 1 || visual.tls != ctx->tls || visual.wrap_count >= 32 ||
        !victor_has_wrap_owner(actor) ||
        !victor_live(ctx, actor, 0x148) || (mem_read32(ctx, actor + 0x144) & 0x220u)) return;
    float cur = vfp_from_s(cur_bits), step = vfp_from_s(step_bits);
    float end = vfp_from_s(mem_read32(ctx, actor + 0x20));
    if (!(end > 1.f && step > 0.f && cur < end && cur + step >= end)) return;
    for (unsigned i = 0; i < visual.wrap_count; ++i)
        if (visual.wrapped[i] == actor) return;
    visual.wrapped[visual.wrap_count++] = actor;
}

void victor_wrap_before_advance(Context *ctx, uint32_t actor, uint32_t sp) {
    if (!visual.wrap_count || !victor_active(ctx)) return;
    unsigned i = 0;
    while (i < visual.wrap_count && visual.wrapped[i] != actor) ++i;
    if (i == visual.wrap_count) return;
    visual.wrapped[i] = visual.wrapped[--visual.wrap_count];
    if (!victor_has_wrap_owner(actor) ||
        !victor_live(ctx, actor, 0x148) || (mem_read32(ctx, actor + 0x144) & 0x220u) ||
        (sp & 7) || sp < 8192 || !victor_live(ctx, sp - 8192, 4096) ||
        !victor_live(ctx, sp - 4096, 4096)) return;
    float cur = vfp_from_s(mem_read32(ctx, actor + 0x18));
    float end = vfp_from_s(mem_read32(ctx, actor + 0x20));
    if (!(end > 1.f && cur >= end && cur <= end + 2.f)) return;
    uint32_t vt = mem_read32(ctx, actor);
    if (vt < 0x100000u || vt >= 0x800000u ||
        !ctx->read_pages[vt >> 12] || !ctx->read_pages[(vt + 0x1bu) >> 12]) return;
    uint32_t cb = mem_read32(ctx, vt + 0x18);
    if (!cb || !ctx->host->lookup(ctx, cb)) return;
    Context call = *ctx;
    uint32_t fp[32] = {0}, status = *ctx->fpscr;
    call.vfp = fp; call.fpscr = &status; call.budget = 1000000;
    call.exclusive = 0; call.r[13] = sp;
    victor_invoke(&call, cb, actor, mem_read32(ctx, actor + 0x4e) & 0xffffu, 0);
}

static int victor_sample(Context *ctx, uint32_t sp, VictorTarget t, int camera) {
    uint32_t p = t.owner;
    if (!victor_live(ctx, p, 0x188)) return 1;
    if (camera) {
        if (visual.view != visual.output || mem_read32(ctx, p) || mem_read32(ctx, p + 0x64) != visual.target ||
            !victor_live(ctx, visual.output, 0xb0) ||
            mem_read32(ctx, visual.output + 0x94) != visual.lens ||
            mem_read32(ctx, visual.output + 0x9c) != visual.scene || !victor_live(ctx, visual.world, 0xb10) ||
            !victor_live(ctx, visual.target, 4) || mem_read32(ctx, visual.target) != t.type ||
            mem_read32(ctx, visual.world + 0x14) != t.binding) return 1;
    } else {
        float rate = vfp_from_s(mem_read32(ctx, p + 0x24));
        if (mem_read32(ctx, p) != t.type || mem_read32(ctx, p + 0x44) != t.binding ||
            !(rate > 0.f && rate <= 2.f)) return 1;
        // 003AA750 visits the child inside the parent solve. An earlier
        // standalone solve would overwrite the spring pose in +C8.
        if (t.entry == 0x003A7768u) {
            uint32_t parent = victor_hair_parent(ctx, p);
            for (unsigned i=0; parent && i<visual.count; ++i) {
                VictorTarget a = visual.tracks[i];
                if (a.owner == parent && a.entry == 0x003A8E18u &&
                    a.type == mem_read32(ctx, parent) &&
                    a.binding == mem_read32(ctx, parent+0x44)) return 1;
            }
        }
        // Leave clip completion, including callbacks, to a logic tick. An extra
        // draw sample crossing the end here would otherwise skip the finish
        // callback and let the next logic tick loop the clip from zero.
        // Cover non-wrap-owner actors plus both gym rope-descent clips
        // (082890EC end 38, 082899F8 end 100) without stalling ordinary
        // walk/run/skate loops.
        float cur = vfp_from_s(mem_read32(ctx, p + 0x18));
        float end = vfp_from_s(mem_read32(ctx, p + 0x20));
        if (t.entry == 0x003A8E18u && end > 0.f && cur < end && cur + rate >= end &&
            (!victor_has_wrap_owner(p) ||
             (end > 37.f && end <= 38.5f && cur >= 37.5f) ||
             (end > 99.f && end <= 101.f && cur >= 99.f))) return 1;
    }
    Code proc = ctx->host->lookup(ctx, t.entry);
    if (!proc) return 0;
    // A nested AOT call uses the unused stack below the current SP. Preserve
    // the caller's flags, registers and scheduling budget.
    Context call = *ctx;
    uint32_t fp[32] = {0}, status = *ctx->fpscr;
    call.vfp = fp;
    call.fpscr = &status;
    call.budget = 1000000;
    call.exclusive = 0;
    call.r[0] = p;
    call.r[1] = camera ? visual.output : 0;
    call.r[2] = camera ? visual.world : 0;
    call.r[3] = camera ? visual.target : 0;
    call.r[13] = sp;
    call.r[14] = 0x0010E704u;
    call.r[15] = t.entry;
    fp[0] = camera ? 0x3D088889u : 0;
    visual.eye = 0;
    visual.sampling = camera ? 2 : 1;
    uint32_t result = proc(&call);
    if (camera && result == 0x0010E704u && !call.exit && call.r[13] == sp) {
        result = victor_publish(&call, 0x003609A8u, visual.view, 1);
    }
    if (!camera && result == 0x0010E704u && !call.exit && call.r[13] == sp) {
        int attached = 0;
        for (unsigned i = 0; i < visual.models; ++i) {
            VictorModel pair = visual.bindings[i];
            if (pair.actor != p || !victor_attached(ctx, pair)) continue;
            attached = 1;
            result = victor_publish(&call, pair.entry, pair.model, p);
            if (result == 0x0010E704u && !call.exit && call.r[13] == sp &&
                !victor_publish_hands(&call, sp, p)) result = 0;
            if (result == 0x0010E704u) victor_shadow_pose(ctx, p);
            break;
        }
        if (!attached && t.entry == 0x003A8E18u) {
            // Standalone skin actors still carry RHand attachments; the
            // hand node must evaluate on the extra pass too.
            if (!victor_publish_skin(&call, sp, p) ||
                !victor_publish_hands(&call, sp, p)) result = 0;
        }
    }
    visual.sampling = 0;
    return result == 0x0010E704u && !call.exit && call.r[13] == sp;
}

// Cameras without explicit lens seeks can use an automatically advancing
// track. Follow the same bindings as 37C92C -> 363C08 -> 38945C. The
// graph consumes +38 and clears +58. The previous time is already in +3c.
static uint32_t victor_lens_clock(Context *ctx, uint32_t lens) {
    if (!victor_live(ctx, lens, 0x90)) return 0;
    uint32_t slots = mem_read32(ctx, lens+0x8c);
    if (!victor_live(ctx, slots, 16) || !mem_read32(ctx,slots+8)) return 0;
    uint32_t slot = mem_read32(ctx,slots+12);
    if (!victor_live(ctx,slot,20) || (mem_read32(ctx,slot+4) >> 16) != 1) return 0;
    uint32_t group = mem_read32(ctx,slot+16);
    if (!victor_live(ctx,group,0x2c) || mem_read32(ctx,group) != 0x0059B128u ||
        mem_read32(ctx,group+0x24) != 1) return 0;
    uint32_t binding = mem_read32(ctx,group+0x28);
    if (!victor_live(ctx,binding,12)) return 0;
    uint32_t child = mem_read32(ctx,binding+8);
    if (!victor_live(ctx,child,0x34) || mem_read32(ctx,child) != 0x0059B7DCu ||
        ((mem_read32(ctx,child+0x1c) >> 8) & 255) != 2) return 0;
    uint32_t track = mem_read32(ctx,child+0x30);
    return victor_live(ctx,track,0x5c) ? track : 0;
}

// Sample original assets at a fractional timeline position. Script start,
// end, sound and dialogue commands are deliberately never dispatched here.
static int victor_sequence(Context *ctx, uint32_t sp) {
    unsigned b = visual.bank;
    if (!visual.used[b] || !victor_live(ctx, visual.graph, 0x40) ||
        !victor_live(ctx, visual.lens_owner, 0xb0) ||
        mem_read32(ctx, visual.graph) != visual.graph_type ||
        mem_read32(ctx, visual.lens_owner) != visual.lens_type) return 1;
    if (visual.cast && (!victor_live(ctx, visual.cast, 8) ||
        mem_read32(ctx, visual.cast + 4) != visual.first_actor)) return 1;
    int changed = 0, explicit_lens = 0;
    uint32_t fp[32] = {0}, status = *ctx->fpscr;
    Context c = *ctx;
    c.vfp = fp;
    c.fpscr = &status;
    c.r[13] = sp;
    c.exclusive = 0;
    c.budget = 1000000;
    // DllFieldDemo seeks scene models and actor clips independently.
    // Seek the lens last so that the graph sees a single timeline time.
    const uint32_t order[] = {0x00451704u, 0x00397CF0u, 0x0037C92Cu};
    int demo = visual.demo && VICTOR_FIELD_DEMO && visual.models;
    for (unsigned pass = demo ? 0 : 2; pass < 3; ++pass) {
        for (unsigned i = 0; i < visual.used[b]; ++i) {
            const VictorKey *k = &visual.keys[b][i];
            uint32_t p = k->owner;
            if (pass == 2 && k->entry == order[2] && p == visual.lens_owner) explicit_lens = 1;
            if (!k->split || k->entry != order[pass] || !victor_live(ctx, p, 0x188) ||
                mem_read32(ctx, p) != k->type) continue;
            if (pass == 0 && (mem_read32(ctx, p + 0x168) != k->binding ||
                k->arg >= mem_read32(ctx, p + 0x178))) continue;
            if (pass == 1) {
                if (mem_read32(ctx, p + 0x24) ||
                    !(k->frame < vfp_from_s(mem_read32(ctx, p + 0x20)))) continue;
                unsigned j = 0;
                for (; j < visual.models; ++j)
                    if (visual.bindings[j].actor == p && victor_attached(ctx, visual.bindings[j])) break;
                if (j == visual.models) continue;
            }
            if (pass == 2 && p != visual.lens_owner) continue;
            float frame = k->frame;
            memcpy(fp, &frame, sizeof(frame));
            if (victor_publish(&c, k->entry, p, k->arg) != 0x0010E704u || c.exit || c.r[13] != sp) return 0;
            changed = 1;
            if (pass == 0) visual.model_seek = 1;
            if (pass == 1 && (victor_publish(&c, 0x003A8E18u, p, 0) != 0x0010E704u ||
                c.exit || c.r[13] != sp)) return 0;
        }
    }
    uint32_t clock = visual.demo && !explicit_lens ? victor_lens_clock(ctx,visual.lens_owner) : 0;
    uint32_t end = 0, flags = 0;
    if (clock) {
        end = mem_read32(ctx,clock+0x38);
        flags = mem_read32(ctx,clock+0x58);
        float next = vfp_from_s(end), old = vfp_from_s(mem_read32(ctx,clock+0x3c));
        if (old >= 0 && next > old && next-old <= 2.f && (flags & 255) == 1) {
            mem_write32(ctx,clock+0x38,vfp_to_s(ctx,old + (next-old)*0.5f));
            changed = 1;
        } else clock = 0;
    }
    if (!changed) return 1;
    int ok = victor_publish(&c, 0x0037C014u, visual.graph, 0) == 0x0010E704u && !c.exit && c.r[13] == sp;
    if (clock) {
        mem_write32(ctx,clock+0x38,end);
        mem_write32(ctx,clock+0x58,flags);
    }
    if (!ok) return 0;
    // The graph rebuilds local model matrices. Restore the attached
    // skeletons in world space afterwards, including stationary actors.
    if (demo) {
        for (unsigned i = 0; i < visual.models; ++i) {
            VictorModel pair = visual.bindings[i];
            if (!victor_attached(ctx, pair)) continue;
            if (victor_publish(&c, pair.entry, pair.model, pair.actor) != 0x0010E704u ||
                c.exit || c.r[13] != sp) return 0;
        }
        // A field NPC can publish directly into its own skin node without
        // either of the clothing/model wrappers above.
        for (unsigned i = 0; i < visual.skin_count; ++i) {
            uint32_t actor = visual.skins[i].actor;
            unsigned j = 0;
            while (j < visual.models && visual.bindings[j].actor != actor) ++j;
            if (j < visual.models) continue;
            for (j = 0; j < i && visual.skins[j].actor != actor; ++j) {}
            if (j == i && !victor_publish_skin(&c, sp, actor)) return 0;
        }
    }
    visual.published = victor_publish(&c, 0x003609A8u, visual.lens_owner, 1) == 0x0010E704u &&
                       !c.exit && c.r[13] == sp;
    return visual.published;
}

void victor_render(Context *ctx, uint32_t sp) {
    if (!victor_active(ctx) || sp < 8192 || (sp & 7) ||
        !ctx->write_pages[(sp-1) >> 12] || !ctx->write_pages[(sp-4096) >> 12] ||
        !ctx->write_pages[(sp-8192) >> 12]) return;
    uint64_t now = victor_now(ctx);
    if (now <= visual.last || visual.last != visual.start ||
        now - visual.start > 268111856ull / 12 || (mem_read32(ctx, 0x01F00110u) & 1u)) return;
    visual.last = now;
    visual.wrap_count = 0;
    for (unsigned i = 0; i < visual.count; ++i)
        if (!victor_sample(ctx, sp, visual.tracks[i], 0)) { visual.epoch = 0; return; }
    if (visual.effect_count) {
        visual.sampling = 1;
        int ok = victor_effects(ctx, sp);
        visual.sampling = 0;
        if (!ok) { visual.epoch = 0; return; }
    }
    if (visual.used[visual.bank]) {
        visual.sampling = 1;
        int ok = victor_sequence(ctx, sp);
        visual.sampling = 0;
        if (!ok) { visual.epoch = 0; return; }
    }
    if (visual.script.active) {
        visual.sampling = 2;
        visual.published = victor_script_end(ctx, sp);
        visual.sampling = 0;
        if (!visual.published) visual.epoch = 0;
    }
    if (visual.camera.owner && !victor_sample(ctx, sp, visual.camera, 1)) visual.epoch = 0;
}
#endif
