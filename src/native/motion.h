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
    if (step > 0.9999f && step < 1.0001f) return 1.0f;
    return step > 2.0f ? 2.0f : step;
}

static inline float victor_motion(Context *ctx, uint32_t owner) {
    static _Thread_local VictorMotionClock clocks[1024];
    uint32_t epoch = mem_read32(ctx, 0x01F00120u);
    if ((epoch >> 24) != 0xD7u || !owner) return 1.0f;
    uint64_t now = mem_read32(ctx, 0x01F00118u);
    now |= (uint64_t)mem_read32(ctx, 0x01F0011Cu) << 32;
    uint32_t slot = (owner * 2654435761u) >> 22;
    return victor_elapsed(&clocks[slot], owner, epoch, now);
}
