// Optional side channel read by the frontend on the emulation thread after
// run_frame. Guest pointers are recorded as numeric IDs, never dereferenced
// by the reader. No allocations, filesystem access or GPU waits on this path.
void victor_matrix(Context *, unsigned, uint32_t, uint32_t);
void victor_event(unsigned, uint32_t, uint32_t, uint32_t, uint32_t, unsigned);
#ifdef VICTOR_VISUAL_IMPL
// Sixteen u32 words per record. 0..3 are kind, object, source and count.
// Matrix records keep the first submitted matrix of each kind per object.
// An occupied hash bucket always checks the actual key before coalescing.
static _Thread_local struct {
    uint32_t rows[384][16], count, dropped, slots[1024];
} dump;

static uint32_t *victor_row(unsigned kind, uint32_t object, uint32_t source) {
    unsigned bucket = ((object ^ (kind * 0x9e3779b9u)) * 2654435761u) >> 22;
    while (dump.slots[bucket]) {
        uint32_t *row = dump.rows[dump.slots[bucket] - 1];
        if (row[0] == kind && row[1] == object) {
            ++row[3];
            return 0;
        }
        bucket = (bucket + 1) & 1023;
    }
    if (dump.count >= 384) { ++dump.dropped; return 0; }
    uint32_t *row = dump.rows[dump.count++];
    dump.slots[bucket] = dump.count;
    row[0] = kind; row[1] = object; row[2] = source; row[3] = 1;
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

// Version the symbol so a previous DLL simply supplies no observations.
// First word is the overflow count. The return value is in words.
RECOMP_EXPORT uint32_t victor_frame_v1(uint32_t *out, uint32_t capacity) {
    unsigned words = 16*dump.count;
    if (capacity < 1+words) return 0;
    out[0] = dump.dropped;
    memcpy(out+1, dump.rows, words * sizeof(uint32_t));
    memset(dump.slots, 0, sizeof(dump.slots));
    dump.count = dump.dropped = 0;
    return 1+words;
}
#endif
