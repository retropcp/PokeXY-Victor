// Only linked into a title when all seven generated functions match.
// The main thread collects live bindings during a normal logic step. Never
// retain guest memory mappings or queued work across a load/module change.
void victor_begin(Context *);
void victor_camera(Context *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_model(Context *, uint32_t, uint32_t);
void victor_view(Context *, uint32_t);
void victor_track(Context *, uint32_t, uint32_t);
int victor_sampling(void);
void victor_render(Context *, uint32_t);

#ifdef VICTOR_VISUAL_IMPL
typedef struct {
    uint32_t owner, entry, type, binding;
} VictorTarget;

static _Thread_local struct {
    uint64_t start, last;
    uint32_t epoch, tls, count, models;
    int sampling;
    VictorTarget camera, tracks[64], bindings[64];
    uint32_t output, world, target, view, lens, scene;
} visual;

static uint64_t victor_now(Context *ctx) {
    return mem_read32(ctx, 0x01F00118u) |
           ((uint64_t)mem_read32(ctx, 0x01F0011Cu) << 32);
}

static int victor_live(Context *ctx, uint32_t p, uint32_t size) {
    return p >= 0x08000000u && p < 0x40000000u && !(p & 3) &&
           ctx->write_pages[p >> 12] && ctx->write_pages[(p + size - 1) >> 12];
}

void victor_begin(Context *ctx) {
    visual.epoch = mem_read32(ctx, 0x01F00114u) == 0x58594454u ?
                   mem_read32(ctx, 0x01F00120u) : 0;
    visual.tls = ctx->tls;
    visual.start = visual.last = victor_now(ctx);
    visual.models = visual.count = visual.camera.owner = visual.view = 0;
}

int victor_sampling(void) { return visual.sampling; }

static int victor_active(Context *ctx) {
    return !visual.sampling && visual.tls == ctx->tls &&
           (visual.epoch >> 24) == 0xD7 &&
           visual.epoch == mem_read32(ctx, 0x01F00120u);
}

void victor_camera(Context *ctx, uint32_t entry, uint32_t owner,
                   uint32_t output, uint32_t world, uint32_t target) {
    if (!victor_active(ctx) || !victor_live(ctx, owner, 0x140) ||
        !victor_live(ctx, output, 4) || !victor_live(ctx, world, 0xb10) ||
        !victor_live(ctx, target, 4)) return;
    visual.camera = (VictorTarget){owner, entry, mem_read32(ctx, target),
                                  mem_read32(ctx, world + 0x14)};
    visual.view = 0;
    visual.output = output;
    visual.world = world;
    visual.target = target;
}

// Only publish through the same camera object that the normal field pass
// refreshed. The solver writes eye and target, not the final view matrices.
void victor_view(Context *ctx, uint32_t output) {
    if (!victor_active(ctx) || !visual.camera.owner || visual.output != output ||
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

// The clip evaluator and the skeleton used for rendering are separate.
// Reuse only an already attached actor/model pair from this logic step.
void victor_model(Context *ctx, uint32_t model, uint32_t actor) {
    if (!victor_active(ctx) || visual.models == 64 ||
        !victor_live(ctx, actor, 0x188) || !victor_live(ctx, model, 0x948) ||
        mem_read32(ctx, model + 0x93c) != actor) return;
    visual.bindings[visual.models++] = (VictorTarget){
        actor, model, mem_read32(ctx, model), mem_read32(ctx, model + 0x6c)};
}

static uint32_t victor_publish(Context *call, uint32_t entry, uint32_t object, uint32_t arg) {
    Code proc = call->host->lookup(call, entry);
    if (!proc) return 0;
    call->r[0] = object;
    call->r[1] = arg;
    call->r[2] = call->r[3] = 0;
    call->r[14] = 0x0010E704u;
    call->r[15] = entry;
    return proc(call);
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
        if (mem_read32(ctx, p) != t.type || mem_read32(ctx, p + 0x44) != t.binding ||
            mem_read32(ctx, p + 0x24) != 0x3F800000u) return 1;
        // Leave clip completion, including callbacks, to a logic tick.
        if (t.entry == 0x003A8E18u && (mem_read32(ctx, p + 0x144) & 0x20) &&
            vfp_from_s(mem_read32(ctx, p + 0x18)) + 1.f >=
            vfp_from_s(mem_read32(ctx, p + 0x20))) return 1;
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
    visual.sampling = 1;
    uint32_t result = proc(&call);
    if (camera && result == 0x0010E704u && !call.exit && call.r[13] == sp) {
        result = victor_publish(&call, 0x003609A8u, visual.view, 1);
    }
    if (!camera && result == 0x0010E704u && !call.exit && call.r[13] == sp) {
        for (unsigned i = 0; i < visual.models; ++i) {
            VictorTarget pair = visual.bindings[i];
            uint32_t model = pair.entry;
            if (pair.owner != p || !pair.binding || !victor_live(ctx, model, 0x948) ||
                mem_read32(ctx, model) != pair.type || mem_read32(ctx, model + 0x6c) != pair.binding ||
                mem_read32(ctx, model + 0x93c) != p) continue;
            result = victor_publish(&call, 0x00465238u, model, p);
            break;
        }
    }
    visual.sampling = 0;
    return result == 0x0010E704u && !call.exit && call.r[13] == sp;
}

void victor_render(Context *ctx, uint32_t sp) {
    if (!victor_active(ctx) || sp < 8192 || (sp & 7) ||
        !ctx->write_pages[(sp-1) >> 12] || !ctx->write_pages[(sp-4096) >> 12] ||
        !ctx->write_pages[(sp-8192) >> 12]) return;
    uint64_t now = victor_now(ctx);
    if (now <= visual.last || now - visual.start >= 268111856ull / 30) return;
    visual.last = now;
    for (unsigned i = 0; i < visual.count; ++i)
        if (!victor_sample(ctx, sp, visual.tracks[i], 0)) { visual.epoch = 0; return; }
    if (visual.camera.owner && !victor_sample(ctx, sp, visual.camera, 1)) visual.epoch = 0;
}
#endif
