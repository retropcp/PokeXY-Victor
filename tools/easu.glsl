// FSR 1 EASU adapted from AMD FidelityFX SDK ffx_fsr1.h, see LICENSE-FidelityFX.
// Explicit taps allow us to clamp into a 3DS framebuffer inside a larger image.
vec3 easu(sampler2D source, vec2 pixel, vec2 size, vec4 bounds) {
    const vec2 offsets[12] = vec2[12](
        vec2(0,-1), vec2(1,-1),
        vec2(-1,0), vec2(0,0), vec2(1,0), vec2(2,0),
        vec2(-1,1), vec2(0,1), vec2(1,1), vec2(2,1),
        vec2(0,2), vec2(1,2)
    );
    vec3 colors[12];
    float luma[12];
    vec2 base = floor(pixel - 0.5) + 0.5;
    vec2 f = pixel - base;
    for (int i = 0; i < 12; ++i) {
        vec2 coord = clamp((base + offsets[i]) / size, bounds.xy, bounds.zw);
        colors[i] = textureLod(source, coord, 0.0).rgb;
        luma[i] = dot(colors[i], vec3(0.5, 1.0, 0.5));
    }
    vec2 dir = vec2(0);
    float strength = 0.0;
    vec3 lo = colors[3], hi = lo;
    for (int i = 0; i < 4; ++i) {
        int x = i % 2, y = i / 2;
        int k = 3 + x + y * 4;
        float w = (x == 0 ? 1.0-f.x : f.x) * (y == 0 ? 1.0-f.y : f.y);
        vec2 a = vec2(luma[k-1], luma[k-3-y]);
        vec2 b = vec2(luma[k+1], luma[k+4-y]);
        vec2 span = max(abs(a-luma[k]), abs(b-luma[k]));
        vec2 edge = min(abs(b-a) / max(span,vec2(1e-6)), vec2(1));
        dir += (b-a)*w;
        strength += dot(edge,edge)*w;
        lo = min(lo,colors[k]);
        hi = max(hi,colors[k]);
    }
    dir = dot(dir,dir) < 1.0/32768.0 ? vec2(1,0) : normalize(dir);
    strength *= 0.25 * strength;
    vec2 axis = mix(vec2(1), vec2(1.0 / max(abs(dir.x),abs(dir.y)),0.5), strength);
    float lob = mix(0.5,0.21,strength);
    vec3 total = vec3(0);
    float weights = 0.0;
    for (int i = 0; i < 12; ++i) {
        vec2 d = offsets[i]-f;
        vec2 v = vec2(dot(d,dir), dot(d,vec2(-dir.y,dir.x))) * axis;
        float r = min(dot(v,v),1.0/lob);
        float a = lob*r - 1.0, b = 0.4*r - 1.0;
        float w = a*a*(1.5625*b*b - 0.5625);
        total += colors[i] * w;
        weights += w;
    }
    return clamp(total / max(weights,1e-6),lo,hi);
}
