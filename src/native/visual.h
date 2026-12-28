// XY skeleton and view sampling, before skinning or packing camera commands.
// No script callbacks, texture registers, pixel history or draw matching.
#ifndef VICTOR_POSE_H
#define VICTOR_POSE_H
#include <math.h>
#include <stdint.h>
#include <string.h>

typedef struct { float v[12]; } XYTransform;
typedef struct {
    uint32_t source, owner, channel, epoch, tls;
    uint64_t tick, interval;
    int held, sampled;
    XYTransform key, pose;
} XYTrack;

// Factor the basis into a proper rotation and signed axis lengths. Skip
// sheared, singular and non-finite transforms instead of changing their shape.
static int xy_rotation(const float *m, float *scale, float *q) {
    float r[9];
    for (int i = 0; i < 3; ++i) {
        float x = m[i], y = m[i+4], z = m[i+8];
        float len = sqrtf(x*x+y*y+z*z);
        if (!(len > 0.00001f && len < 10000.f)) return 0;
        scale[i] = len;
        r[i] = x/len; r[3+i] = y/len; r[6+i] = z/len;
    }
    for (int i = 0; i < 3; ++i) {
        int j = (i+1)%3;
        if (fabsf(r[i]*r[j]+r[i+3]*r[j+3]+r[i+6]*r[j+6]) > 0.015f) return 0;
    }
    float det = r[0]*(r[4]*r[8]-r[5]*r[7]) + r[1]*(r[5]*r[6]-r[3]*r[8])
              + r[2]*(r[3]*r[7]-r[4]*r[6]);
    if (det < 0) {
        r[2] = -r[2]; r[5] = -r[5]; r[8] = -r[8]; scale[2] = -scale[2];
    }
    float trace = r[0]+r[4]+r[8];
    if (trace > 0) {
        float s = 2.f*sqrtf(1.f+trace);
        q[0]=(r[7]-r[5])/s; q[1]=(r[2]-r[6])/s; q[2]=(r[3]-r[1])/s; q[3]=s*.25f;
    } else {
        int i = r[0] >= r[4] ? 0 : 1;
        if (r[8] > r[4*i]) i = 2;
        int j = (i+1)%3, k = (i+2)%3;
        float s = 2.f*sqrtf(1.f+r[4*i]-r[4*j]-r[4*k]);
        q[i]=s*.25f; q[j]=(r[i*3+j]+r[j*3+i])/s; q[k]=(r[i*3+k]+r[k*3+i])/s;
        q[3]=(r[k*3+j]-r[j*3+k])/s;
    }
    return 1;
}

// Shortest-arc normalized quaternion blend. At a steady 60 Hz the sample
// is the exact spherical midpoint between the two native poses.
static int xy_blend(const XYTransform *a, const XYTransform *b, float alpha, XYTransform *out) {
    float distance = 0;
    for (int i=3;i<12;i+=4) {
        float d = b->v[i]-a->v[i];
        distance += d*d;
        out->v[i] = a->v[i]+d*alpha;
    }
    if (!(distance < 64.f*64.f)) return 0;
    float s[3], t[3], q[4], p[4];
    if (!xy_rotation(a->v,s,q) || !xy_rotation(b->v,t,p) || s[2]*t[2] <= 0) return 0;
    for (int i=0;i<3;i++) {
        if (t[i]/s[i] < .5f || t[i]/s[i] > 2.f) return 0;
        s[i] += (t[i]-s[i])*alpha;
    }
    float dot = 0, len = 0;
    for (int i=0;i<4;i++) dot += q[i]*p[i];
    if (fabsf(dot) < .12f) return 0;
    for (int i=0;i<4;i++) {
        q[i] += ((dot < 0 ? -p[i] : p[i])-q[i])*alpha;
        len += q[i]*q[i];
    }
    float x=q[0],y=q[1],z=q[2],w=q[3], k=2.f/len;
    float *m=out->v;
    m[0]=(1-k*(y*y+z*z))*s[0]; m[1]=k*(x*y-z*w)*s[1]; m[2]=k*(x*z+y*w)*s[2];
    m[4]=k*(x*y+z*w)*s[0]; m[5]=(1-k*(x*x+z*z))*s[1]; m[6]=k*(y*z-x*w)*s[2];
    m[8]=k*(x*z-y*w)*s[0]; m[9]=k*(y*z+x*w)*s[1]; m[10]=(1-k*(x*x+y*y))*s[2];
    return 1;
}

// Blend only on a new key. The following draw submits the exact pose.
static const XYTransform *xy_sample(Context *ctx, uint32_t source, uint32_t owner,
                                    uint32_t channel, const XYTransform *input) {
    static _Thread_local XYTrack tracks[2048];
    if (mem_read32(ctx,0x01F00114u) != 0x58594454u ||
        mem_read32(ctx,0x01F0010Cu) != 60u) return NULL;
    uint32_t epoch = mem_read32(ctx,0x01F00120u);
    if ((epoch>>24) != 0xD7u) return NULL;
    uint64_t tick = mem_read32(ctx,0x01F00118u) | ((uint64_t)mem_read32(ctx,0x01F0011Cu)<<32);
    uint32_t hash = source*2654435761u + owner*2246822519u + channel*3266489917u;
    XYTrack *slot = NULL;
    for (unsigned n=0;n<12;n++) {
        XYTrack *candidate = &tracks[((hash>>11)+n)&2047u];
        if (candidate->epoch == epoch && candidate->tls == ctx->tls &&
            candidate->source == source && candidate->owner == owner && candidate->channel == channel) {
            slot = candidate;
            break;
        }
        if (!slot && (candidate->epoch != epoch || tick-candidate->tick > 268111856ull/24)) slot = candidate;
    }
    if (!slot) return NULL;
    int same = slot->epoch == epoch && slot->tls == ctx->tls && slot->source == source &&
               slot->owner == owner && slot->channel == channel;
    int equal = same && !memcmp(&slot->key,input,sizeof(*input));
    if (same && slot->tick == tick) {
        if (!equal) slot->held = slot->sampled = 0;
        return slot->sampled ? &slot->pose : NULL;
    }
    uint64_t dt = tick-slot->tick;
    int adjacent = same && dt >= 268111856ull/80 && dt <= 268111856ull/45;
    // Detect a held key from the draw itself. A queued camera or cutscene
    // may submit a frame after the script update. Do not force either phase
    // onto a track already changing at 60 Hz. Render one interval behind,
    // weighting the earlier interval by the actual two-frame duration.
    slot->sampled = 0;
    if (adjacent && slot->held && !equal) {
        float alpha = (float)slot->interval / (float)(slot->interval + dt);
        slot->sampled = xy_blend(&slot->key,input,alpha,&slot->pose);
    }
    slot->held = adjacent && equal;
    slot->interval = dt;
    slot->key = *input;
    slot->source = source; slot->owner = owner; slot->channel = channel;
    slot->tick = tick; slot->epoch = epoch; slot->tls = ctx->tls;
    return slot->sampled ? &slot->pose : NULL;
}

// The two palette branches use disjoint halves of the game's 0x780-byte
// scratch area. Stage the sampled pose in the unused half. Never write to
// the actor's original joint array or to an inverse-bind matrix.
static uint32_t xy_joint(Context *ctx, uint32_t src, uint32_t model, uint32_t channel,
                         uint32_t scratch) {
    const uint8_t *data = mem_read_span(ctx,src,48);
    XYTransform key;
    if (data) memcpy(&key,data,48);
    else {
        for (int i=0;i<12;i++) {
            uint32_t v=mem_read32(ctx,src+4*i);
            memcpy(&key.v[i],&v,4);
        }
    }
    const XYTransform *pose = xy_sample(ctx,src,model,channel,&key);
    if (!pose) return src;
    uint8_t *out = mem_write_span(ctx,scratch,48);
    if (out) memcpy(out,pose,48);
    else {
        for (int i=0;i<12;i++) {
            uint32_t v;
            memcpy(&v,&pose->v[i],4);
            mem_write32(ctx,scratch+4*i,v);
        }
    }
    return scratch;
}
#endif
