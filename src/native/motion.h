// Generated only in the verified camera and animation translation units.
// Each track advances by its own elapsed game time. No pointers into guest
// memory are retained. Rates are relative to the original 30 Hz step.
typedef struct {
    uint64_t tick;
    uint32_t owner, epoch;
} VictorMotionClock;

static inline float victor_elapsed(VictorMotionClock *clock, uint32_t owner,
                                   uint32_t epoch, uint64_t now) {
    const uint64_t hz = 268111856ull;
    uint64_t elapsed = now - clock->tick;
    int restart = clock->owner != owner || clock->epoch != epoch ||
                  now < clock->tick || elapsed > hz / 12;
    clock->tick = now;
    clock->owner = owner;
    clock->epoch = epoch;
    if (restart) return 1.0f;
    if (!elapsed) return 0.0f;
    float step = (float)elapsed * (30.0f / (float)hz);
    // Preserve exact integer boundaries on the legacy clock. A long hitch
    // cannot fast-forward a clip or destabilize a camera spring.
    if (step > 0.4999f && step < 0.5001f) return 0.5f;
    if (step > 0.9999f && step < 1.0001f) return 1.0f;
    return step > 2.0f ? 2.0f : step;
}

uint64_t victor_pose_clock(Context *, uint32_t, uint64_t);

static inline float victor_rate(Context *ctx, uint32_t owner, int half_start) {
    static _Thread_local VictorMotionClock clocks[1024];
    if (mem_read32(ctx, 0x01F00114u) != 0x58594454u ||
        mem_read32(ctx, 0x01F0010Cu) != 60u) return 1.f;
    uint32_t epoch = mem_read32(ctx, 0x01F00120u);
    if ((epoch >> 24) != 0xD7u || !owner) return 1.0f;
    uint64_t now = mem_read32(ctx, 0x01F00118u);
    now |= (uint64_t)mem_read32(ctx, 0x01F0011Cu) << 32;
    now = victor_pose_clock(ctx, epoch, now);
    uint32_t slot = (owner * 2654435761u) >> 22;
    // Evict the oldest of four slots on collision. Two active clips that
    // hash alike must not keep restarting one another at a full step.
    VictorMotionClock *clock = &clocks[slot];
    for (unsigned i = 0; i < 4; ++i) {
        VictorMotionClock *c = &clocks[(slot+i) & 1023];
        if (c->owner == owner && c->epoch == epoch) { clock = c; break; }
        if (c->epoch != epoch || c->tick < clock->tick) clock = c;
    }
    int fresh = clock->owner != owner || clock->epoch != epoch || now < clock->tick ||
                now - clock->tick > 268111856ull/12;
    float step = victor_elapsed(clock, owner, epoch, now);
    return half_start && fresh ? 0.5f : step;
}

static inline float victor_motion(Context *ctx, uint32_t owner) {
    return victor_rate(ctx, owner, 0);
}

static inline float victor_head_step(Context *ctx, uint32_t owner) {
    return victor_rate(ctx, owner, 1);
}

// Two half-tick decays must leave the same residual as one authored tick.
static inline float victor_half_gain(float gain) {
    return gain > 0.f && gain < 1.f ? 1.f - sqrtf(1.f - gain) : gain;
}
