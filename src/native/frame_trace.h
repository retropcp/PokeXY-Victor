// Optional side channel read by the frontend on the emulation thread after
// run_frame. Guest pointers are recorded as numeric IDs, never dereferenced
// by the reader. No allocations, filesystem access or GPU waits on this path.
void victor_matrix(Context *, unsigned, uint32_t, uint32_t);
void victor_event(unsigned, uint32_t, uint32_t, uint32_t, uint32_t, unsigned);
void victor_matrix_ordered(Context *, unsigned, uint32_t, uint32_t);
void victor_node_publish(Context *, uint32_t);
void victor_effect_sample(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_effect_result(Context *);
void victor_submit_regular(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
void victor_submit_skinned(Context *, uint32_t, uint32_t, uint32_t, uint32_t);
#ifdef VICTOR_VISUAL_IMPL
// Sixteen u32 words per record. 0..3 are kind, object, source and either a
// call count (coalesced observation kinds) or an ordered event sequence id.
// Kinds 1..12 keep the first sample per kind/object for compact summaries;
// kinds 13..25 append every submission in scene-graph order so extra-pass
// overwrites, duplicate draws and effect pulses remain visible.
#define VICTOR_TRACE_MAX 4096u
#define VICTOR_TRACE_SLOTS 8192u
static _Thread_local struct {
    uint32_t rows[VICTOR_TRACE_MAX][16], count, dropped, seq, slots[VICTOR_TRACE_SLOTS];
    uint32_t effect_seq, effect_node, effect_curve;
} dump;

static int victor_trace_live(Context *ctx, uint32_t p, uint32_t size) {
    return p >= 0x08000000u && p < 0x40000000u && !(p & 3) && size && size <= 0x1000u &&
           ctx->write_pages[p >> 12] && ctx->write_pages[(p + size - 1) >> 12];
}

static uint32_t victor_trace_word(Context *ctx, uint32_t p) {
    return victor_trace_live(ctx, p, 4) ? mem_read32(ctx, p) : 0;
}

static uint32_t *victor_row(unsigned kind, uint32_t object, uint32_t source) {
    unsigned bucket = ((object ^ (kind * 0x9e3779b9u)) * 2654435761u) &
                      (VICTOR_TRACE_SLOTS - 1u);
    while (dump.slots[bucket]) {
        uint32_t *row = dump.rows[dump.slots[bucket] - 1];
        if (row[0] == kind && row[1] == object) {
            ++row[3];
            return 0;
        }
        bucket = (bucket + 1) & (VICTOR_TRACE_SLOTS - 1u);
    }
    if (dump.count >= VICTOR_TRACE_MAX) { ++dump.dropped; return 0; }
    uint32_t *row = dump.rows[dump.count++];
    dump.slots[bucket] = dump.count;
    row[0] = kind; row[1] = object; row[2] = source; row[3] = 1;
    return row;
}

static uint32_t *victor_trace_append(unsigned kind, uint32_t object,
                                     uint32_t source, uint32_t seq) {
    if (dump.count >= VICTOR_TRACE_MAX) { ++dump.dropped; return 0; }
    uint32_t *row = dump.rows[dump.count++];
    row[0] = kind; row[1] = object; row[2] = source; row[3] = seq;
    memset(row + 4, 0, 48);
    return row;
}

void victor_matrix(Context *ctx, unsigned kind, uint32_t object, uint32_t src) {
    uint32_t *row = victor_row(kind, object, src);
    if (!row) return;
    // The same 12 words are read immediately afterwards by the game.
    for (unsigned i=0; i<12; ++i) row[4+i] = mem_read32(ctx, src + i*4);
}

void victor_event(unsigned kind, uint32_t object, uint32_t source,
                  uint32_t value, uint32_t step, unsigned extra) {
    uint32_t *row = victor_row(kind, object, source);
    if (!row) return;
    memset(row+4, 0, 48);
    row[4] = value; row[5] = step; row[6] = extra;
}

// Kinds 13 view, 14 world, 15 skin, 16 rigid, 17 aux: every matrix handed to
// the game's GPU submission path, in order, after any timing adjustment.
void victor_matrix_ordered(Context *ctx, unsigned kind, uint32_t object, uint32_t src) {
    if (!victor_trace_live(ctx, src, 48)) return;
    uint32_t seq = ++dump.seq;
    uint32_t *row = victor_trace_append(kind, object, src, seq);
    if (!row) return;
    for (unsigned i=0; i<12; ++i) row[4+i] = mem_read32(ctx, src + i*4);
}

// Node publish (f_003095F4 at 00309624). Records the node's world (+0x8c)
// and local (+0x38) 3x4 matrices and its scene-graph metadata with one id.
// Kinds 18 world, 19 local, 20 meta.
void victor_node_publish(Context *ctx, uint32_t node) {
    if (!victor_trace_live(ctx, node, 4)) return;
    uint32_t seq = ++dump.seq;
    uint32_t type = mem_read32(ctx, node);
    if (victor_trace_live(ctx, node + 0x38, 48) &&
        victor_trace_live(ctx, node + 0x8c, 48)) {
        uint32_t *world = victor_trace_append(18, node, type, seq);
        if (world) for (unsigned i=0; i<12; ++i)
            world[4+i] = mem_read32(ctx, node + 0x8c + i*4);
        uint32_t *local = victor_trace_append(19, node, type, seq);
        if (local) for (unsigned i=0; i<12; ++i)
            local[4+i] = mem_read32(ctx, node + 0x38 + i*4);
    }
    uint32_t *meta = victor_trace_append(20, node, type, seq);
    if (!meta) return;
    uint32_t list = victor_trace_word(ctx, node + 0x144);
    meta[4]  = victor_trace_word(ctx, node + 0xec);   // scene flags
    meta[5]  = victor_trace_word(ctx, node + 0x78);   // model/render pointer
    meta[6]  = victor_trace_word(ctx, node + 0x84);   // sub-object pointer
    meta[7]  = list;                                  // child/binding list
    meta[8]  = list ? victor_trace_word(ctx, list + 4) : 0;
    meta[9]  = list ? victor_trace_word(ctx, list + 8) : 0;
    meta[10] = victor_trace_word(ctx, node + 0x40);
    meta[11] = victor_trace_word(ctx, node + 0x178);
    meta[12] = victor_trace_word(ctx, node + 0x148);
    meta[13] = victor_trace_word(ctx, node + 0x14c);
    meta[14] = victor_trace_word(ctx, node + 0x150);
    meta[15] = victor_trace_word(ctx, node + 0x154);
}

// Effect evaluator sample (00382614) and post-evaluation matrix (00382618).
// Kinds 21 sample, 22 matrix-before, 23 matrix-after.
void victor_effect_sample(Context *ctx, uint32_t curve, uint32_t object,
                          uint32_t binding, uint32_t time) {
    uint32_t node = object >= 0x38u ? object - 0x38u : 0;
    uint32_t slot = binding >= 8u ? binding - 8u : 0;
    uint32_t seq = ++dump.seq;
    dump.effect_seq = seq;
    dump.effect_node = node;
    dump.effect_curve = curve;
    if (victor_trace_live(ctx, object, 48)) {
        uint32_t *row = victor_trace_append(22, node, curve, seq);
        if (row) for (unsigned i=0; i<12; ++i)
            row[4+i] = mem_read32(ctx, object + i*4);
    }
    uint32_t *row = victor_trace_append(21, node, curve, seq);
    if (!row) return;
    uint32_t resource = victor_trace_word(ctx, slot + 0x1c);
    row[4]  = time;
    row[5]  = slot;
    row[6]  = victor_trace_word(ctx, binding);
    row[7]  = resource;
    row[8]  = victor_trace_word(ctx, slot + 0x2c);
    row[9]  = victor_trace_word(ctx, slot + 0x30);
    row[10] = victor_trace_word(ctx, slot + 0x0);
    row[11] = victor_trace_word(ctx, slot + 0x4);
    row[12] = victor_trace_word(ctx, slot + 0xc);
    row[13] = victor_trace_word(ctx, slot + 0x18);
    row[14] = victor_trace_word(ctx, slot + 0x20);
    row[15] = victor_trace_word(ctx, slot + 0x34);
}

void victor_effect_result(Context *ctx) {
    uint32_t node = dump.effect_node;
    if (!node || !victor_trace_live(ctx, node + 0x38, 48)) return;
    uint32_t *row = victor_trace_append(23, node, dump.effect_curve, dump.effect_seq);
    if (!row) return;
    for (unsigned i=0; i<12; ++i) row[4+i] = mem_read32(ctx, node + 0x38 + i*4);
}

// Render entry submissions: f_00380084 (regular/world) and f_0048D31C
// (skinned). Kinds 24 and 25 capture the live node and its arguments.
static void victor_submit_common(Context *ctx, unsigned kind, uint32_t object,
                                 uint32_t type, uint32_t a1, uint32_t a2, uint32_t a3) {
    if (!victor_trace_live(ctx, object, 4)) return;
    uint32_t seq = ++dump.seq;
    uint32_t *row = victor_trace_append(kind, object, type, seq);
    if (!row) return;
    uint32_t list = victor_trace_word(ctx, object + 0x144);
    row[4]  = a1;
    row[5]  = a2;
    row[6]  = a3;
    row[7]  = victor_trace_word(ctx, object + 0xec);
    row[8]  = victor_trace_word(ctx, object + 0x78);
    row[9]  = victor_trace_word(ctx, object + 0x84);
    row[10] = victor_trace_word(ctx, object + 0x40);
    row[11] = victor_trace_word(ctx, object + 0x178);
    row[12] = list;
    row[13] = list ? victor_trace_word(ctx, list + 4) : 0;
    row[14] = victor_trace_word(ctx, object + 0x8c);
    row[15] = victor_trace_word(ctx, object + 0xbc);
}

void victor_submit_regular(Context *ctx, uint32_t node, uint32_t a1,
                           uint32_t a2, uint32_t a3) {
    uint32_t type = victor_trace_word(ctx, node);
    victor_submit_common(ctx, 24, node, type, a1, a2, a3);
}

void victor_submit_skinned(Context *ctx, uint32_t object, uint32_t a1,
                           uint32_t a2, uint32_t a3) {
    uint32_t type = victor_trace_word(ctx, object);
    victor_submit_common(ctx, 25, object, type, a1, a2, a3);
}

// Version the symbol so a previous DLL simply supplies no observations.
// First word is the overflow count. The return value is in words.
RECOMP_EXPORT uint32_t victor_frame_v1(uint32_t *out, uint32_t capacity) {
    unsigned words = 16*dump.count;
    if (capacity < 1+words) return 0;
    out[0] = dump.dropped;
    memcpy(out+1, dump.rows, words * sizeof(uint32_t));
    memset(dump.slots, 0, sizeof(dump.slots));
    dump.count = dump.dropped = dump.seq = 0;
    dump.effect_seq = dump.effect_node = dump.effect_curve = 0;
    return 1+words;
}
#endif
