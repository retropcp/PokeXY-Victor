// The only additional native calls allowed between two logic ticks are
// the verified field camera solver and the corresponding view update.
void victor_begin(Context *);
void victor_camera(Context *, uint32_t, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_view(Context *, uint32_t);
int victor_sampling(void);
void victor_render(Context *, uint32_t);

#ifdef VICTOR_VISUAL_IMPL
typedef struct {
    uint32_t owner, entry, type, binding;
} VictorTarget;

static _Thread_local struct {
    uint64_t start, last;
    uint32_t epoch, tls;
    int sampling;
    VictorTarget camera;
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
    visual.camera.owner = visual.view = 0;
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

static int victor_sample(Context *ctx, uint32_t sp, VictorTarget t) {
    uint32_t p = t.owner;
    if (!victor_live(ctx, p, 0x188)) return 1;
    if (visual.view != visual.output || mem_read32(ctx, p) || mem_read32(ctx, p + 0x64) != visual.target ||
            !victor_live(ctx, visual.output, 0xb0) ||
            mem_read32(ctx, visual.output + 0x94) != visual.lens ||
            mem_read32(ctx, visual.output + 0x9c) != visual.scene || !victor_live(ctx, visual.world, 0xb10) ||
            !victor_live(ctx, visual.target, 4) || mem_read32(ctx, visual.target) != t.type ||
            mem_read32(ctx, visual.world + 0x14) != t.binding) return 1;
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
    call.r[1] = visual.output;
    call.r[2] = visual.world;
    call.r[3] = visual.target;
    call.r[13] = sp;
    call.r[14] = 0x0010E704u;
    call.r[15] = t.entry;
    fp[0] = 0x3D088889u;
    visual.sampling = 1;
    uint32_t result = proc(&call);
    if (result == 0x0010E704u && !call.exit && call.r[13] == sp) {
        result = victor_publish(&call, 0x003609A8u, visual.view, 1);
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
    if (visual.camera.owner && !victor_sample(ctx, sp, visual.camera)) visual.epoch = 0;
}
#endif
