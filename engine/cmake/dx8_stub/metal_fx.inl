// Rallypoint: the Enhanced renderer's effects on Metal (macOS). Included by metal_backend.mm before the render encoder code.
//
// The Windows build gets these effects from the native Vulkan backend (WW3D2/gfx_vulkan.cpp, from ModernGeneralsZH). The engine
// talks to both through the same hooks (VkGfx_* in gfx_vulkan.h); on macOS they forward to the MetalFx_* functions below.
//
// Frame flow with Enhanced on (GENERALS_GFX=metal, set by the launcher):
//   VkGfx_BeginScene3D -> the 3D views are drawn into fx.scene (an offscreen colour texture) with a depth buffer that is kept
//   VkGfx_EndScene3D   -> post passes: dynamic lights (added onto the scene), ambient occlusion, bloom, shockwave distortion,
//                         grading, FXAA into the drawable; the interface is then drawn on top of it as before.
// Inside the scene: particle draws (VkGfx_SoftDraws) fade where they meet the ground, from a copy of the depth buffer taken at
// the first particle draw; scorch marks (VkGfx_ScorchRelief) are lit as shallow craters from their height map in stage 1.
// MSAA is off with Enhanced (FXAA replaces it); the backend's own experimental shadow maps are not used.

static NSString* const kPostShaderSource = @R"METAL(
#include <metal_stdlib>
using namespace metal;

struct PostU {
    float4 texel;       // 1/w, 1/h, w, h of the pass' output
    float4 p0;          // bloom threshold, knee, bloom intensity, ambient occlusion strength
    float4 p1;          // saturation, contrast, fxaa on, dynamic light strength
    float4 vp;          // the 3D viewport in pixels (x, y, w, h) of the full size scene
    float4 full;        // full scene size (w, h), number of lights, number of shockwaves
    float4x4 invVP;     // clip space -> world
    float4x4 VP;        // world -> clip space
    float4 cam;         // camera position (world), ao radius
    float4 lightPos[12];
    float4 lightCol[12];
    float4 wave[24];    // per shockwave: (cx, cy, amplitude, relative width) (e1.xy, e2.xy) (life, 0, 0, 0)
    float4 p2;          // vignette strength, cinematic colour look, sharpening, unused
};

struct VOut { float4 pos [[position]]; float2 uv; };

vertex VOut post_vs(uint vid [[vertex_id]]) {
    float2 p = float2((vid << 1) & 2, vid & 2);
    VOut o; o.pos = float4(p * 2.0 - 1.0, 0.0, 1.0); o.uv = float2(p.x, 1.0 - p.y);
    return o;
}

static float luma(float3 c) { return dot(c, float3(0.299, 0.587, 0.114)); }

static float hashNoise(float2 p) {
    uint2 v = uint2(p);
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    v ^= v >> 16u;
    v.x += v.y * 1664525u; v.y += v.x * 1664525u;
    v ^= v >> 16u;
    return float(v.x) * (1.0 / 4294967296.0);
}

// world position of a full size pixel, from the scene depth
static float3 worldAt(depth2d<float> depth, constant PostU& u, float2 pix) {
    uint2 q = uint2(clamp(pix, float2(0.0), u.full.xy - 1.0));
    float d = depth.read(q);
    float2 ndc = float2((pix.x - u.vp.x) / u.vp.z * 2.0 - 1.0, 1.0 - (pix.y - u.vp.y) / u.vp.w * 2.0);
    float4 w = u.invVP * float4(ndc, d, 1.0);
    return w.xyz / w.w;
}

static bool inScene(constant PostU& u, float2 pix) {
    return pix.x >= u.vp.x && pix.y >= u.vp.y && pix.x < u.vp.x + u.vp.z && pix.y < u.vp.y + u.vp.w;
}

static float2 srcTexel(texture2d<float> t) { return 1.0 / float2(t.get_width(), t.get_height()); }

// what a scene colour gives to the glow: nothing below the threshold, a soft knee around it
static float3 brightPart(float3 c, constant PostU& u) {
    float b = max(c.r, max(c.g, c.b));
    float soft = clamp(b - u.p0.x + u.p0.y, 0.0, 2.0 * u.p0.y);
    soft = soft * soft / (4.0 * u.p0.y + 1e-4);
    return c * (max(soft, b - u.p0.x) / max(b, 1e-4));
}

// bright pass and first down sample: 13 taps (a centre box and four overlapping corner boxes), so a small bright light keeps a
// steady glow when it moves across pixels instead of flickering
fragment float4 bloom_down0(VOut in [[stage_in]], texture2d<float> src [[texture(0)]], sampler s [[sampler(0)]], constant PostU& u [[buffer(0)]]) {
    float2 o = srcTexel(src);
    float3 inner = brightPart(src.sample(s, in.uv + float2(-o.x, -o.y)).rgb, u) + brightPart(src.sample(s, in.uv + float2(o.x, -o.y)).rgb, u) +
                   brightPart(src.sample(s, in.uv + float2(-o.x, o.y)).rgb, u) + brightPart(src.sample(s, in.uv + float2(o.x, o.y)).rgb, u);
    float3 centre = brightPart(src.sample(s, in.uv).rgb, u);
    float3 edges = brightPart(src.sample(s, in.uv + float2(2.0 * o.x, 0.0)).rgb, u) + brightPart(src.sample(s, in.uv - float2(2.0 * o.x, 0.0)).rgb, u) +
                   brightPart(src.sample(s, in.uv + float2(0.0, 2.0 * o.y)).rgb, u) + brightPart(src.sample(s, in.uv - float2(0.0, 2.0 * o.y)).rgb, u);
    float3 corners = brightPart(src.sample(s, in.uv + 2.0 * o).rgb, u) + brightPart(src.sample(s, in.uv - 2.0 * o).rgb, u) +
                     brightPart(src.sample(s, in.uv + float2(2.0 * o.x, -2.0 * o.y)).rgb, u) + brightPart(src.sample(s, in.uv + float2(-2.0 * o.x, 2.0 * o.y)).rgb, u);
    return float4(inner * 0.125 + centre * 0.125 + edges * 0.0625 + corners * 0.03125, 1.0);
}

fragment float4 bloom_down(VOut in [[stage_in]], texture2d<float> src [[texture(0)]], sampler s [[sampler(0)]], constant PostU& u [[buffer(0)]]) {
    float2 o = srcTexel(src);
    float3 c = 0.5 * src.sample(s, in.uv).rgb;
    c += 0.125 * (src.sample(s, in.uv + float2(-o.x, -o.y)).rgb + src.sample(s, in.uv + float2(o.x, -o.y)).rgb +
                  src.sample(s, in.uv + float2(-o.x, o.y)).rgb + src.sample(s, in.uv + float2(o.x, o.y)).rgb);
    return float4(c, 1.0);
}

// up sample (tent), added onto the next larger level by the pipeline's blend
fragment float4 bloom_up(VOut in [[stage_in]], texture2d<float> src [[texture(0)]], sampler s [[sampler(0)]], constant PostU& u [[buffer(0)]]) {
    float2 o = srcTexel(src);
    float3 c = 4.0 * src.sample(s, in.uv).rgb;
    c += 2.0 * (src.sample(s, in.uv + float2(o.x, 0)).rgb + src.sample(s, in.uv - float2(o.x, 0)).rgb +
                src.sample(s, in.uv + float2(0, o.y)).rgb + src.sample(s, in.uv - float2(0, o.y)).rgb);
    c += src.sample(s, in.uv + o).rgb + src.sample(s, in.uv - o).rgb + src.sample(s, in.uv + float2(o.x, -o.y)).rgb + src.sample(s, in.uv + float2(-o.x, o.y)).rgb;
    return float4(c / 16.0, 1.0);
}

// ambient occlusion: a hemisphere of world space samples around the pixel's surface, at half resolution
fragment float4 ao_pass(VOut in [[stage_in]], depth2d<float> depth [[texture(0)]], constant PostU& u [[buffer(0)]]) {
    float2 pix = in.uv * u.full.xy;
    if (!inScene(u, pix)) return float4(1.0);
    float d = depth.read(uint2(clamp(pix, float2(0.0), u.full.xy - 1.0)));
    if (d >= 0.99999) return float4(1.0);
    float3 P = worldAt(depth, u, pix);
    float3 Px = worldAt(depth, u, pix + float2(2.0, 0.0)) - P;
    float3 Py = worldAt(depth, u, pix + float2(0.0, 2.0)) - P;
    float3 N = normalize(cross(Py, Px));
    if (dot(N, u.cam.xyz - P) < 0.0) N = -N;
    float3 T = normalize(abs(N.z) < 0.9 ? cross(N, float3(0, 0, 1)) : cross(N, float3(1, 0, 0)));
    float3 B = cross(N, T);
    float rot = hashNoise(pix) * 6.2831853;
    float R = u.cam.w;
    float occl = 0.0;
    const int K = 12;
    for (int k = 0; k < K; ++k) {
        float fk = (float(k) + 0.5) / float(K);
        float a = rot + float(k) * 2.3999632;               // golden angle
        float r = sqrt(fk);
        float h = sqrt(max(0.0, 1.0 - r * r));
        float3 dir = (T * cos(a) + B * sin(a)) * r + N * h;
        float3 S = P + dir * R * mix(0.25, 1.0, fk);
        float4 c = u.VP * float4(S, 1.0);
        if (c.w <= 0.0) continue;
        float2 ndc = c.xy / c.w;
        float2 sp = float2(u.vp.x + (ndc.x * 0.5 + 0.5) * u.vp.z, u.vp.y + (0.5 - ndc.y * 0.5) * u.vp.w);
        if (!inScene(u, sp)) continue;
        float3 Q = worldAt(depth, u, sp);
        float dq = distance(Q, u.cam.xyz), ds = distance(S, u.cam.xyz);
        if (dq < ds - 0.5) occl += saturate(1.0 - distance(Q, P) / (R * 2.5));
    }
    float ao = 1.0 - occl / float(K);
    return float4(ao, ao, ao, 1.0);
}

fragment float4 ao_blur(VOut in [[stage_in]], texture2d<float> src [[texture(0)]], sampler s [[sampler(0)]], constant PostU& u [[buffer(0)]]) {
    float2 o = srcTexel(src);
    float a = 0.0;
    for (int y = -1; y <= 1; ++y)
        for (int x = -1; x <= 1; ++x)
            a += src.sample(s, in.uv + float2(x, y) * o).r;
    return float4(a / 9.0);
}

// light pulses of the game (explosions, muzzle flashes) lighting their surroundings: multiplied onto the scene through
// programmable blending (Apple GPUs read the colour attachment)
fragment float4 lights_pass(VOut in [[stage_in]], float4 dst [[color(0)]], depth2d<float> depth [[texture(0)]], constant PostU& u [[buffer(0)]]) {
    float2 pix = in.uv * u.full.xy;
    if (!inScene(u, pix)) return dst;
    float d = depth.read(uint2(clamp(pix, float2(0.0), u.full.xy - 1.0)));
    if (d >= 0.99999) return dst;
    float3 P = worldAt(depth, u, pix);
    float3 N = normalize(cross(worldAt(depth, u, pix + float2(0.0, 1.0)) - P, worldAt(depth, u, pix + float2(1.0, 0.0)) - P));
    if (dot(N, u.cam.xyz - P) < 0.0) N = -N;
    float3 sum = float3(0.0);
    int n = int(u.full.z);
    for (int i = 0; i < n; ++i) {
        float3 L = u.lightPos[i].xyz - P;
        float dist = length(L);
        float range = u.lightPos[i].w;
        if (dist >= range) continue;
        float att = 1.0 - dist / range;
        att *= att;
        float ndl = saturate(dot(N, L / max(dist, 1e-3)) * 0.6 + 0.4);
        sum += u.lightCol[i].rgb * att * ndl;
    }
    return float4(dst.rgb * (1.0 + sum * u.p1.w), dst.a);
}

// shockwave rings: a radial push of the picture in front of the wave and a pull behind it, with a faint bright crest
static float2 shockOffset(constant PostU& u, float2 pix, thread float& bright) {
    float2 off = float2(0.0);
    int n = int(u.full.w);
    for (int i = 0; i < n; ++i) {
        float4 a = u.wave[i * 3], b = u.wave[i * 3 + 1], c = u.wave[i * 3 + 2];
        float2 e1 = b.xy, e2 = b.zw;
        float det = e1.x * e2.y - e1.y * e2.x;
        if (abs(det) < 1e-3) continue;
        float2 rel = pix - a.xy;
        float2 q = float2(rel.x * e2.y - rel.y * e2.x, -rel.x * e1.y + rel.y * e1.x) / det;   // ellipse coordinates, ring at 1
        float r = length(q);
        float x = (r - 1.0) / a.w;
        if (abs(x) > 2.4) continue;
        float g = 2.95 * x * exp(-1.6 * x * x);
        float2 dir = length(rel) > 1e-3 ? normalize(rel) : float2(0.0);
        off -= dir * a.z * g;
        bright += 0.30 * exp(-3.0 * x * x) * c.x;
    }
    return off;
}

// scene + bloom, ambient occlusion, shockwaves, soft highlight roll-off and grading
fragment float4 composite(VOut in [[stage_in]], texture2d<float> scene [[texture(0)]], texture2d<float> bloom [[texture(1)]],
                          texture2d<float> ao [[texture(2)]], sampler s [[sampler(0)]], constant PostU& u [[buffer(0)]]) {
    float2 pix = in.uv * u.full.xy;
    float bright = 0.0;
    float2 uv = in.uv;
    if (u.full.w > 0.0 && inScene(u, pix)) uv = (pix + shockOffset(u, pix, bright)) / u.full.xy;
    float3 c = scene.sample(s, uv).rgb;
    c *= 1.0 + bright;
    if (inScene(u, pix)) {
        if (u.p0.w > 0.0) c *= mix(1.0, ao.sample(s, in.uv).r, u.p0.w);
        if (u.p0.z > 0.0) c += bloom.sample(s, in.uv).rgb * u.p0.z;
        // soft roll-off of highlights instead of a hard clip, then saturation and contrast
        float m = max(c.r, max(c.g, c.b));
        if (m > 0.8) c *= (0.8 + (1.0 - exp(-(m - 0.8) * 2.5)) * 0.2) / m;
        float l = luma(c);
        c = mix(float3(l), c, u.p1.x);
        c = (c - 0.5) * u.p1.y + 0.5;
        if (u.p2.y > 0.0) {
            // cinematic look: shadows lean cool, highlights warm
            float3 tint = mix(float3(0.95, 1.0, 1.06), float3(1.05, 1.0, 0.93), smoothstep(0.15, 0.75, saturate(luma(c))));
            c *= mix(float3(1.0), tint, u.p2.y);
        }
        if (u.p2.x > 0.0) {
            // vignette: the corners of the 3D picture fall off a little (the interface is drawn afterwards and stays as it is)
            float2 q = (pix - u.vp.xy) / max(u.vp.zw, float2(1.0)) - 0.5;
            c *= 1.0 - u.p2.x * 0.55 * smoothstep(0.18, 0.62, dot(q, q));
        }
    }
    if (u.texel.z < 0.0) return float4(ao.sample(s, in.uv).rrr, 1.0);     // MTL_FX_DEBUG=ao: the ambient occlusion buffer alone
    float n = hashNoise(pix) + hashNoise(pix + float2(173.0, 91.0)) - 1.0;
    return float4(saturate(c + n / 255.0), 1.0);
}

// FXAA (a compact variant of the quality preset)
static float3 fxaa(texture2d<float> src, sampler s, float2 uv, float2 o, float3 rgbM) {
    float lNW = luma(src.sample(s, uv + float2(-o.x, -o.y)).rgb), lNE = luma(src.sample(s, uv + float2(o.x, -o.y)).rgb);
    float lSW = luma(src.sample(s, uv + float2(-o.x, o.y)).rgb), lSE = luma(src.sample(s, uv + float2(o.x, o.y)).rgb);
    float lM = luma(rgbM);
    float lMin = min(lM, min(min(lNW, lNE), min(lSW, lSE))), lMax = max(lM, max(max(lNW, lNE), max(lSW, lSE)));
    if (lMax - lMin < max(0.0312, lMax * 0.125)) return rgbM;
    float2 dir = float2(-((lNW + lNE) - (lSW + lSE)), ((lNW + lSW) - (lNE + lSE)));
    float reduce = max((lNW + lNE + lSW + lSE) * 0.03125, 1.0 / 128.0);
    float rcp = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * rcp, float2(-8.0), float2(8.0)) * o;
    float3 a = 0.5 * (src.sample(s, uv + dir * (1.0 / 3.0 - 0.5)).rgb + src.sample(s, uv + dir * (2.0 / 3.0 - 0.5)).rgb);
    float3 b = a * 0.5 + 0.25 * (src.sample(s, uv - dir * 0.5).rgb + src.sample(s, uv + dir * 0.5).rgb);
    float lB = luma(b);
    return (lB < lMin || lB > lMax) ? a : b;
}

// anti-aliasing and sharpening into the drawable
fragment float4 fxaa_pass(VOut in [[stage_in]], texture2d<float> src [[texture(0)]], sampler s [[sampler(0)]], constant PostU& u [[buffer(0)]]) {
    float2 o = srcTexel(src);
    float3 rgbM = src.sample(s, in.uv).rgb;
    float3 c = rgbM;
    if (u.p1.z >= 0.5) c = fxaa(src, s, in.uv, o, rgbM);
    if (u.p2.z > 0.0) {
        // the centre is pushed away from the average of its four neighbours, never beyond the darkest or brightest of them (no halos)
        float3 n = src.sample(s, in.uv - float2(0.0, o.y)).rgb, d = src.sample(s, in.uv + float2(0.0, o.y)).rgb;
        float3 l = src.sample(s, in.uv - float2(o.x, 0.0)).rgb, r = src.sample(s, in.uv + float2(o.x, 0.0)).rgb;
        float3 lo = min(rgbM, min(min(n, d), min(l, r))), hi = max(rgbM, max(max(n, d), max(l, r)));
        float3 sharp = clamp(rgbM + (rgbM - (n + d + l + r) * 0.25) * (1.6 * u.p2.z), lo, hi);
        c = saturate(c + sharp - rgbM);
    }
    return float4(c, 1.0);
}
)METAL";

extern "C" { extern MetalContext* g_activeMetalCtx; }

namespace {

struct PostUCPU {
    float texel[4], p0[4], p1[4], vp[4], full[4];
    float invVP[16], VP[16];
    float cam[4];
    float lightPos[12][4], lightCol[12][4];
    float wave[24][4];
    float p2[4];
};

enum { kFxBloomLevels = 5, kFxMaxLights = 12, kFxMaxWaves = 8 };

struct MetalFxState {
    // settings (VkGfx_Configure / the launcher's GEN_GFX)
    int requested = -1;              // GENERALS_GFX=metal; -1 = not read yet
    bool post = true, bloom = true, ao = true, aoHalf = true, fxaa = true, lights = true;
    float lightStrength = 1.0f;
    float bloomStrength = 1.0f, sharpen = 0.0f, vignette = 0.0f;   // Rallypoint (beta): see VkGfx_Settings
    int colorLook = 0;
    bool softParticles = true, smokeShading = true;
    // per frame
    bool inScene = false;
    bool sceneColorLoaded = false, sceneDepthLoaded = false;
    bool drawableLoaded = false;     // the drawable already holds this frame's picture: encoders load it
    bool haveProj = false;
    float VP[16], invVP[16], cam[3];
    int vp[4];
    float projA = 0.0f, projB = 0.0f; // view depth from depth buffer: z = B / (d - A)
    float sun[3] = { 0.5f, -0.4f, 0.75f };
    bool soft = false, depthCopied = false;
    float scorchRelief = 0.0f;
    float lightPos[kFxMaxLights][4], lightCol[kFxMaxLights][4];
    int numLights = 0;
    float wave[kFxMaxWaves * 3][4];
    int numWaves = 0;
    // GPU resources
    id<MTLLibrary> lib = nil;
    id<MTLRenderPipelineState> psBloomDown0 = nil, psBloomDown = nil, psBloomUp = nil, psAo = nil, psAoBlur = nil, psLights = nil, psComposite = nil, psFxaa = nil;
    id<MTLSamplerState> linearClamp = nil;
    id<MTLTexture> scene = nil, ldr = nil, depthCopy = nil, aoA = nil, aoB = nil;
    id<MTLTexture> bloomTex[kFxBloomLevels] = { nil, nil, nil, nil, nil };
    int texW = 0, texH = 0;
    bool texAoHalf = true;           // the size the ambient occlusion targets were made at
    bool failed = false;
};

MetalFxState g_fx;

bool FxRequested()
{
    if (g_fx.requested < 0) {
        const char* g = getenv("GENERALS_GFX");
        g_fx.requested = (g && strcasecmp(g, "metal") == 0) ? 1 : 0;
    }
    return g_fx.requested == 1;
}

// Column-major 4x4 inverse (MESA's gluInvertMatrix). Returns false when singular.
bool Invert4(const float m[16], float out[16])
{
    float inv[16];
    inv[0] = m[5]*m[10]*m[15] - m[5]*m[11]*m[14] - m[9]*m[6]*m[15] + m[9]*m[7]*m[14] + m[13]*m[6]*m[11] - m[13]*m[7]*m[10];
    inv[4] = -m[4]*m[10]*m[15] + m[4]*m[11]*m[14] + m[8]*m[6]*m[15] - m[8]*m[7]*m[14] - m[12]*m[6]*m[11] + m[12]*m[7]*m[10];
    inv[8] = m[4]*m[9]*m[15] - m[4]*m[11]*m[13] - m[8]*m[5]*m[15] + m[8]*m[7]*m[13] + m[12]*m[5]*m[11] - m[12]*m[7]*m[9];
    inv[12] = -m[4]*m[9]*m[14] + m[4]*m[10]*m[13] + m[8]*m[5]*m[14] - m[8]*m[6]*m[13] - m[12]*m[5]*m[10] + m[12]*m[6]*m[9];
    inv[1] = -m[1]*m[10]*m[15] + m[1]*m[11]*m[14] + m[9]*m[2]*m[15] - m[9]*m[3]*m[14] - m[13]*m[2]*m[11] + m[13]*m[3]*m[10];
    inv[5] = m[0]*m[10]*m[15] - m[0]*m[11]*m[14] - m[8]*m[2]*m[15] + m[8]*m[3]*m[14] + m[12]*m[2]*m[11] - m[12]*m[3]*m[10];
    inv[9] = -m[0]*m[9]*m[15] + m[0]*m[11]*m[13] + m[8]*m[1]*m[15] - m[8]*m[3]*m[13] - m[12]*m[1]*m[11] + m[12]*m[3]*m[9];
    inv[13] = m[0]*m[9]*m[14] - m[0]*m[10]*m[13] - m[8]*m[1]*m[14] + m[8]*m[2]*m[13] + m[12]*m[1]*m[10] - m[12]*m[2]*m[9];
    inv[2] = m[1]*m[6]*m[15] - m[1]*m[7]*m[14] - m[5]*m[2]*m[15] + m[5]*m[3]*m[14] + m[13]*m[2]*m[7] - m[13]*m[3]*m[6];
    inv[6] = -m[0]*m[6]*m[15] + m[0]*m[7]*m[14] + m[4]*m[2]*m[15] - m[4]*m[3]*m[14] - m[12]*m[2]*m[7] + m[12]*m[3]*m[6];
    inv[10] = m[0]*m[5]*m[15] - m[0]*m[7]*m[13] - m[4]*m[1]*m[15] + m[4]*m[3]*m[13] + m[12]*m[1]*m[7] - m[12]*m[3]*m[5];
    inv[14] = -m[0]*m[5]*m[14] + m[0]*m[6]*m[13] + m[4]*m[1]*m[14] - m[4]*m[2]*m[13] - m[12]*m[1]*m[6] + m[12]*m[2]*m[5];
    inv[3] = -m[1]*m[6]*m[11] + m[1]*m[7]*m[10] + m[5]*m[2]*m[11] - m[5]*m[3]*m[10] - m[9]*m[2]*m[7] + m[9]*m[3]*m[6];
    inv[7] = m[0]*m[6]*m[11] - m[0]*m[7]*m[10] - m[4]*m[2]*m[11] + m[4]*m[3]*m[10] + m[8]*m[2]*m[7] - m[8]*m[3]*m[6];
    inv[11] = -m[0]*m[5]*m[11] + m[0]*m[7]*m[9] + m[4]*m[1]*m[11] - m[4]*m[3]*m[9] - m[8]*m[1]*m[7] + m[8]*m[3]*m[5];
    inv[15] = m[0]*m[5]*m[10] - m[0]*m[6]*m[9] - m[4]*m[1]*m[10] + m[4]*m[2]*m[9] + m[8]*m[1]*m[6] - m[8]*m[2]*m[5];
    float det = m[0]*inv[0] + m[1]*inv[4] + m[2]*inv[8] + m[3]*inv[12];
    if (det == 0.0f) return false;
    det = 1.0f / det;
    for (int i = 0; i < 16; ++i) out[i] = inv[i] * det;
    return true;
}

void Mul4(const float a[16], const float b[16], float out[16])   // column-major: out = a * b
{
    for (int c = 0; c < 4; ++c)
        for (int r = 0; r < 4; ++r)
            out[c * 4 + r] = a[0 * 4 + r] * b[c * 4 + 0] + a[1 * 4 + r] * b[c * 4 + 1] + a[2 * 4 + r] * b[c * 4 + 2] + a[3 * 4 + r] * b[c * 4 + 3];
}

id<MTLRenderPipelineState> FxPipeline(MetalContext* ctx, const char* fs, MTLPixelFormat fmt, bool additive)
{
    id<MTLFunction> v = [g_fx.lib newFunctionWithName:@"post_vs"];
    id<MTLFunction> f = [g_fx.lib newFunctionWithName:[NSString stringWithUTF8String:fs]];
    if (!v || !f) { [v release]; [f release]; return nil; }
    MTLRenderPipelineDescriptor* pd = [[MTLRenderPipelineDescriptor alloc] init];
    pd.vertexFunction = v;
    pd.fragmentFunction = f;
    pd.colorAttachments[0].pixelFormat = fmt;
    if (additive) {
        pd.colorAttachments[0].blendingEnabled = YES;
        pd.colorAttachments[0].sourceRGBBlendFactor = MTLBlendFactorOne;
        pd.colorAttachments[0].destinationRGBBlendFactor = MTLBlendFactorOne;
        pd.colorAttachments[0].sourceAlphaBlendFactor = MTLBlendFactorOne;
        pd.colorAttachments[0].destinationAlphaBlendFactor = MTLBlendFactorOne;
    }
    NSError* err = nil;
    id<MTLRenderPipelineState> ps = [ctx->device newRenderPipelineStateWithDescriptor:pd error:&err];
    if (!ps) fprintf(stderr, "[fx] pipeline %s failed: %s\n", fs, err ? [[err localizedDescription] UTF8String] : "?");
    [pd release]; [v release]; [f release];
    return ps;
}

bool FxBuildShaders(MetalContext* ctx)
{
    if (g_fx.lib || g_fx.failed) return g_fx.lib != nil;
    NSError* err = nil;
    g_fx.lib = [ctx->device newLibraryWithSource:kPostShaderSource options:nil error:&err];
    if (!g_fx.lib) {
        fprintf(stderr, "[fx] post shaders failed to compile: %s\n", err ? [[err localizedDescription] UTF8String] : "?");
        g_fx.failed = true;
        return false;
    }
    g_fx.psBloomDown0 = FxPipeline(ctx, "bloom_down0", MTLPixelFormatRGBA16Float, false);
    g_fx.psBloomDown = FxPipeline(ctx, "bloom_down", MTLPixelFormatRGBA16Float, false);
    g_fx.psBloomUp = FxPipeline(ctx, "bloom_up", MTLPixelFormatRGBA16Float, true);
    g_fx.psAo = FxPipeline(ctx, "ao_pass", MTLPixelFormatR16Float, false);
    g_fx.psAoBlur = FxPipeline(ctx, "ao_blur", MTLPixelFormatR16Float, false);
    g_fx.psLights = FxPipeline(ctx, "lights_pass", MTLPixelFormatBGRA8Unorm, false);
    g_fx.psComposite = FxPipeline(ctx, "composite", MTLPixelFormatBGRA8Unorm, false);
    g_fx.psFxaa = FxPipeline(ctx, "fxaa_pass", MTLPixelFormatBGRA8Unorm, false);
    MTLSamplerDescriptor* sd = [[MTLSamplerDescriptor alloc] init];
    sd.minFilter = MTLSamplerMinMagFilterLinear; sd.magFilter = MTLSamplerMinMagFilterLinear;
    sd.sAddressMode = MTLSamplerAddressModeClampToEdge; sd.tAddressMode = MTLSamplerAddressModeClampToEdge;
    g_fx.linearClamp = [ctx->device newSamplerStateWithDescriptor:sd];
    [sd release];
    if (!g_fx.psComposite || !g_fx.psFxaa) { g_fx.failed = true; return false; }
    fprintf(stderr, "[fx] Enhanced renderer (Metal): post processing ready\n");
    return true;
}

id<MTLTexture> FxTexture(MetalContext* ctx, MTLPixelFormat fmt, int w, int h, MTLTextureUsage usage)
{
    MTLTextureDescriptor* d = [MTLTextureDescriptor texture2DDescriptorWithPixelFormat:fmt width:(NSUInteger)(w > 0 ? w : 1)
                                                                                height:(NSUInteger)(h > 0 ? h : 1) mipmapped:NO];
    d.usage = usage;
    d.storageMode = MTLStorageModePrivate;
    return [ctx->device newTextureWithDescriptor:d];
}

void FxReleaseTargets()
{
    id<MTLTexture>* all[] = { &g_fx.scene, &g_fx.ldr, &g_fx.depthCopy, &g_fx.aoA, &g_fx.aoB };
    for (id<MTLTexture>* t : all) { if (*t) { [*t release]; *t = nil; } }
    for (int i = 0; i < kFxBloomLevels; ++i) if (g_fx.bloomTex[i]) { [g_fx.bloomTex[i] release]; g_fx.bloomTex[i] = nil; }
    g_fx.texW = g_fx.texH = 0;
}

bool FxEnsureTargets(MetalContext* ctx)
{
    if (!FxBuildShaders(ctx)) return false;
    if (g_fx.scene && g_fx.texW == ctx->width && g_fx.texH == ctx->height && g_fx.texAoHalf == g_fx.aoHalf) return true;
    FxReleaseTargets();
    const int w = ctx->width, h = ctx->height;
    const MTLTextureUsage rt = MTLTextureUsageRenderTarget | MTLTextureUsageShaderRead;
    g_fx.scene = FxTexture(ctx, MTLPixelFormatBGRA8Unorm, w, h, rt);
    g_fx.ldr = FxTexture(ctx, MTLPixelFormatBGRA8Unorm, w, h, rt);
    g_fx.depthCopy = FxTexture(ctx, MTLPixelFormatDepth32Float_Stencil8, w, h, MTLTextureUsageShaderRead);
    // ambient occlusion at half resolution, or at full resolution when asked for (AmbientOcclusionQuality = full): sharper, about four times the work
    const int aoDiv = g_fx.aoHalf ? 2 : 1;
    g_fx.aoA = FxTexture(ctx, MTLPixelFormatR16Float, w / aoDiv, h / aoDiv, rt);
    g_fx.aoB = FxTexture(ctx, MTLPixelFormatR16Float, w / aoDiv, h / aoDiv, rt);
    g_fx.texAoHalf = g_fx.aoHalf;
    int bw = w / 2, bh = h / 2;
    for (int i = 0; i < kFxBloomLevels; ++i, bw /= 2, bh /= 2)
        g_fx.bloomTex[i] = FxTexture(ctx, MTLPixelFormatRGBA16Float, bw > 1 ? bw : 1, bh > 1 ? bh : 1, rt);
    g_fx.texW = w; g_fx.texH = h;
    return g_fx.scene && g_fx.ldr;
}

void FxPass(MetalContext* ctx, id<MTLRenderPipelineState> ps, id<MTLTexture> target, MTLLoadAction load,
            id<MTLTexture> t0, id<MTLTexture> t1, id<MTLTexture> t2, PostUCPU& u)
{
    if (!ps || !target) return;
    MTLRenderPassDescriptor* pass = [MTLRenderPassDescriptor renderPassDescriptor];
    pass.colorAttachments[0].texture = target;
    pass.colorAttachments[0].loadAction = load;
    pass.colorAttachments[0].storeAction = MTLStoreActionStore;
    pass.colorAttachments[0].clearColor = MTLClearColorMake(0, 0, 0, 1);
    id<MTLRenderCommandEncoder> e = [ctx->cmd renderCommandEncoderWithDescriptor:pass];
    u.texel[0] = 1.0f / (float)target.width; u.texel[1] = 1.0f / (float)target.height;
    u.texel[2] = (float)target.width; u.texel[3] = (float)target.height;
    static int s_dbg = -1;
    if (s_dbg < 0) { const char* d = getenv("MTL_FX_DEBUG"); s_dbg = (d && strcmp(d, "ao") == 0) ? 1 : 0; }
    if (s_dbg && ps == g_fx.psComposite) u.texel[2] = -1.0f;
    [e setRenderPipelineState:ps];
    [e setFragmentBytes:&u length:sizeof(u) atIndex:0];
    if (t0) [e setFragmentTexture:t0 atIndex:0];
    if (t1) [e setFragmentTexture:t1 atIndex:1];
    if (t2) [e setFragmentTexture:t2 atIndex:2];
    [e setFragmentSamplerState:g_fx.linearClamp atIndex:0];
    [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
    [e endEncoding];
}

// The post chain: the finished 3D scene (fx.scene, depth in ctx->depthTex) -> the drawable.
void FxRunPost(MetalContext* ctx)
{
    if (!ctx->drawable) {
        ctx->drawable = [[ctx->layer nextDrawable] retain];
        if (!ctx->drawable) return;
    }
    if (!ctx->cmd) ctx->cmd = [[ctx->queue commandBuffer] retain];

    PostUCPU u;
    memset(&u, 0, sizeof(u));
    // glow: strength and where it starts; the colour look sets saturation, contrast and the cinematic tint
    const float saturation = g_fx.colorLook == 1 ? 1.22f : (g_fx.colorLook == 2 ? 1.0f : 1.08f);
    const float contrast = g_fx.colorLook == 1 ? 1.08f : (g_fx.colorLook == 2 ? 1.10f : 1.04f);
    u.p0[0] = g_fx.bloomStrength > 1.3f ? 0.68f : 0.75f; u.p0[1] = 0.25f; u.p0[2] = (g_fx.post && g_fx.bloom) ? 0.55f * g_fx.bloomStrength : 0.0f;
    u.p0[3] = (g_fx.post && g_fx.ao && g_fx.haveProj) ? 0.65f : 0.0f;
    u.p1[0] = g_fx.post ? saturation : 1.0f; u.p1[1] = g_fx.post ? contrast : 1.0f; u.p1[2] = (g_fx.post && g_fx.fxaa) ? 1.0f : 0.0f;
    if (g_fx.post) { u.p2[0] = g_fx.vignette; u.p2[1] = g_fx.colorLook == 2 ? 1.0f : 0.0f; u.p2[2] = g_fx.sharpen; }
    u.p1[3] = g_fx.lightStrength;
    if (g_fx.haveProj) {
        u.vp[0] = (float)g_fx.vp[0]; u.vp[1] = (float)g_fx.vp[1]; u.vp[2] = (float)g_fx.vp[2]; u.vp[3] = (float)g_fx.vp[3];
    } else {
        u.vp[2] = (float)ctx->width; u.vp[3] = (float)ctx->height;
    }
    u.full[0] = (float)ctx->width; u.full[1] = (float)ctx->height;
    memcpy(u.invVP, g_fx.invVP, sizeof(u.invVP));
    memcpy(u.VP, g_fx.VP, sizeof(u.VP));
    u.cam[0] = g_fx.cam[0]; u.cam[1] = g_fx.cam[1]; u.cam[2] = g_fx.cam[2]; u.cam[3] = 9.0f;    // ambient occlusion radius, world units
    const int nl = (g_fx.lights && g_fx.haveProj) ? g_fx.numLights : 0;
    u.full[2] = (float)nl;
    memcpy(u.lightPos, g_fx.lightPos, sizeof(u.lightPos));
    memcpy(u.lightCol, g_fx.lightCol, sizeof(u.lightCol));
    u.full[3] = (float)g_fx.numWaves;
    memcpy(u.wave, g_fx.wave, sizeof(u.wave));

    // lights: multiplied into the scene in place
    if (nl > 0 && g_fx.post) {
        MTLRenderPassDescriptor* pass = [MTLRenderPassDescriptor renderPassDescriptor];
        pass.colorAttachments[0].texture = g_fx.scene;
        pass.colorAttachments[0].loadAction = MTLLoadActionLoad;
        pass.colorAttachments[0].storeAction = MTLStoreActionStore;
        id<MTLRenderCommandEncoder> e = [ctx->cmd renderCommandEncoderWithDescriptor:pass];
        u.texel[0] = 1.0f / ctx->width; u.texel[1] = 1.0f / ctx->height; u.texel[2] = ctx->width; u.texel[3] = ctx->height;
        [e setRenderPipelineState:g_fx.psLights];
        [e setFragmentBytes:&u length:sizeof(u) atIndex:0];
        [e setFragmentTexture:ctx->depthTex atIndex:0];
        [e drawPrimitives:MTLPrimitiveTypeTriangle vertexStart:0 vertexCount:3];
        [e endEncoding];
    }
    // ambient occlusion at half resolution, blurred
    if (u.p0[3] > 0.0f && g_fx.aoA) {
        FxPass(ctx, g_fx.psAo, g_fx.aoA, MTLLoadActionDontCare, ctx->depthTex, nil, nil, u);
        FxPass(ctx, g_fx.psAoBlur, g_fx.aoB, MTLLoadActionDontCare, g_fx.aoA, nil, nil, u);
    }
    // bloom: bright pass, down sampling chain, up sampling added onto each larger level
    if (u.p0[2] > 0.0f) {
        FxPass(ctx, g_fx.psBloomDown0, g_fx.bloomTex[0], MTLLoadActionDontCare, g_fx.scene, nil, nil, u);
        for (int i = 1; i < kFxBloomLevels; ++i)
            FxPass(ctx, g_fx.psBloomDown, g_fx.bloomTex[i], MTLLoadActionDontCare, g_fx.bloomTex[i - 1], nil, nil, u);
        for (int i = kFxBloomLevels - 1; i >= 1; --i) {
            FxPass(ctx, g_fx.psBloomUp, g_fx.bloomTex[i - 1], MTLLoadActionLoad, g_fx.bloomTex[i], nil, nil, u);
        }
    }
    // composite into the LDR image, then FXAA into the drawable
    FxPass(ctx, g_fx.psComposite, g_fx.ldr, MTLLoadActionDontCare, g_fx.scene, g_fx.bloomTex[0] ? g_fx.bloomTex[0] : g_fx.scene,
           g_fx.aoB ? g_fx.aoB : g_fx.scene, u);
    FxPass(ctx, g_fx.psFxaa, ctx->drawable.texture, MTLLoadActionDontCare, g_fx.ldr, nil, nil, u);
    g_fx.drawableLoaded = true;
}

} // namespace

// ---- hooks used by metal_backend.mm ---------------------------------------------------------

// Where the next main encoder renders. nil when Enhanced is off (the original behaviour).
static id<MTLTexture> FxColorTarget(MetalContext* ctx, MTLLoadAction* colorLoad, MTLLoadAction* depthLoad, MTLStoreAction* depthStore)
{
    if (!FxRequested() || g_fx.failed) return nil;
    *depthStore = MTLStoreActionStore;
    if (g_fx.inScene && FxEnsureTargets(ctx)) {
        *colorLoad = g_fx.sceneColorLoaded ? MTLLoadActionLoad : MTLLoadActionClear;
        *depthLoad = g_fx.sceneDepthLoaded ? MTLLoadActionLoad : MTLLoadActionClear;
        g_fx.sceneColorLoaded = g_fx.sceneDepthLoaded = true;
        return g_fx.scene;
    }
    if (!ctx->drawable) return nil;
    *colorLoad = g_fx.drawableLoaded ? MTLLoadActionLoad : MTLLoadActionClear;
    *depthLoad = MTLLoadActionClear;
    g_fx.drawableLoaded = true;
    return ctx->drawable.texture;
}

// Per draw: the scene's camera (first 3D draw of the scene), soft particles and scorch relief.
static void FxBeforeDraw(MetalContext* ctx, const MetalDrawCall* dc, FSParams& fp)
{
    fp.fx[0] = fp.fx[1] = fp.fx[2] = fp.fx[3] = 0.0f;
    if (!FxRequested() || !g_fx.inScene) return;
    if (!g_fx.haveProj && dc->posFloats == 3 && dc->zEnable && dc->vpW > 0) {
        float invW[16], vpm[16];
        if (Invert4(dc->world, invW)) {
            Mul4(dc->mvp, invW, vpm);
            if (Invert4(vpm, g_fx.invVP)) {
                memcpy(g_fx.VP, vpm, sizeof(vpm));
                float iv[16];
                if (Invert4(dc->view, iv)) { g_fx.cam[0] = iv[12]; g_fx.cam[1] = iv[13]; g_fx.cam[2] = iv[14]; }
                g_fx.vp[0] = dc->vpX; g_fx.vp[1] = dc->vpY; g_fx.vp[2] = dc->vpW; g_fx.vp[3] = dc->vpH;
                // projection P = VP * inverse(view): view depth from the depth buffer for the soft particles
                float P[16];
                if (Invert4(dc->view, iv)) { Mul4(vpm, iv, P); g_fx.projA = P[10] / (P[11] != 0.0f ? P[11] : 1.0f); g_fx.projB = P[14]; }
                g_fx.haveProj = true;
            }
        }
    }
    // only blended draws that do not write depth (as in the Vulkan renderer): an opaque, alpha tested particle is left alone
    if (g_fx.soft && g_fx.post && g_fx.softParticles && g_fx.depthCopied && g_fx.projB != 0.0f && dc->blendEnable && !dc->zWriteEnable && dc->zEnable) {
        fp.fx[1] = 18.0f;                    // fade distance in world units
        // how the fade is applied depends on the blend (D3DBLEND: 1 zero, 2 one, 3 source colour): additive draws fade their colour,
        // multiplying ones (dark smoke) fade towards white, the rest fade their alpha and take the smoke shading
        fp.fx[2] = dc->srcBlend == 2 ? 2.0f : (dc->srcBlend == 1 ? (dc->destBlend == 3 ? 3.0f : 2.0f) : 1.0f);
        fp.fx[3] = (g_fx.smokeShading && dc->destBlend == 6) ? 1.0f : 0.0f;     // real alpha blending only (6 = inverse source alpha), not fire
        fp.fx2[0] = g_fx.projA; fp.fx2[1] = g_fx.projB;
        [ctx->enc setFragmentTexture:g_fx.depthCopy atIndex:4];
    }
    if (g_fx.scorchRelief > 0.0f && dc->texture1) {
        fp.fx[0] = g_fx.scorchRelief;
        fp.sun[0] = g_fx.sun[0]; fp.sun[1] = g_fx.sun[1]; fp.sun[2] = g_fx.sun[2];
        [ctx->enc setFragmentTexture:(id<MTLTexture>)dc->texture1 atIndex:3];
    }
}

// End of frame: a scene the engine left open is finished; per-frame state is reset.
static void FxPresent(MetalContext* ctx)
{
    if (!FxRequested()) return;
    if (g_fx.inScene) {
        g_fx.inScene = false;
        if (g_fx.scene) FxRunPost(ctx);
    }
    g_fx.drawableLoaded = false;
    g_fx.numWaves = 0;
}

// ---- the engine's hooks (gfx_vulkan.cpp forwards VkGfx_* here on macOS) -----------------------

extern "C" int MetalFx_Active(void) { return (FxRequested() && !g_fx.failed && g_activeMetalCtx) ? 1 : 0; }

extern "C" void MetalFx_Configure(int post, int bloom, int ao, int aoHalf, int fxaa, int lights, float lightStrength)
{
    g_fx.post = post != 0; g_fx.bloom = bloom != 0; g_fx.ao = ao != 0; g_fx.aoHalf = aoHalf != 0; g_fx.fxaa = fxaa != 0;
    g_fx.lights = lights != 0; g_fx.lightStrength = lightStrength;
}

extern "C" void MetalFx_ConfigureLook(float bloomStrength, int colorLook, float sharpen, float vignette, int softParticles, int smokeShading)
{
    g_fx.bloomStrength = bloomStrength < 0.0f ? 0.0f : (bloomStrength > 3.0f ? 3.0f : bloomStrength);
    g_fx.colorLook = colorLook;
    g_fx.sharpen = sharpen < 0.0f ? 0.0f : (sharpen > 1.0f ? 1.0f : sharpen);
    g_fx.vignette = vignette < 0.0f ? 0.0f : (vignette > 1.0f ? 1.0f : vignette);
    g_fx.softParticles = softParticles != 0; g_fx.smokeShading = smokeShading != 0;
}

extern "C" void MetalFx_BeginScene3D(float sx, float sy, float sz)
{
    MetalContext* ctx = g_activeMetalCtx;
    if (!MetalFx_Active() || !ctx) return;
    if (ctx->enc) { [ctx->enc endEncoding]; [ctx->enc release]; ctx->enc = nil; }
    const float l = sqrtf(sx * sx + sy * sy + sz * sz);
    if (l > 1e-4f) { g_fx.sun[0] = sx / l; g_fx.sun[1] = sy / l; g_fx.sun[2] = sz / l; }
    g_fx.inScene = true;
    g_fx.sceneColorLoaded = g_fx.sceneDepthLoaded = false;
    g_fx.haveProj = false;
    g_fx.depthCopied = false;
}

extern "C" void MetalFx_EndScene3D(void)
{
    MetalContext* ctx = g_activeMetalCtx;
    if (!ctx || !g_fx.inScene) return;
    if (ctx->enc) { [ctx->enc endEncoding]; [ctx->enc release]; ctx->enc = nil; }
    g_fx.inScene = false;
    @autoreleasepool { if (g_fx.scene) FxRunPost(ctx); }
}

extern "C" void MetalFx_SoftDraws(int soft)
{
    MetalContext* ctx = g_activeMetalCtx;
    g_fx.soft = soft != 0;
    if (!ctx || !g_fx.soft || !g_fx.inScene || g_fx.depthCopied || !g_fx.post || !g_fx.softParticles || !g_fx.depthCopy) return;
    // the first particle draw of the scene: a copy of the depth buffer so far, which the particles read
    if (!ctx->enc || !ctx->cmd || !ctx->depthTex) return;
    [ctx->enc endEncoding]; [ctx->enc release]; ctx->enc = nil;
    @autoreleasepool {
        id<MTLBlitCommandEncoder> b = [ctx->cmd blitCommandEncoder];
        [b copyFromTexture:ctx->depthTex toTexture:g_fx.depthCopy];
        [b endEncoding];
    }
    g_fx.depthCopied = true;
    static int s_logged = 0;
    if (!s_logged++) fprintf(stderr, "[fx] soft particles: depth copied for the first particle draw\n");
}

extern "C" int MetalFx_SoftDrawsActive(void) { return g_fx.soft ? 1 : 0; }
extern "C" void MetalFx_ScorchRelief(float strength) { g_fx.scorchRelief = strength; }
extern "C" void MetalFx_ClearDynamicLights(void) { g_fx.numLights = 0; }

extern "C" void MetalFx_AddDynamicLight(const float pos[3], const float color[3], float range)
{
    if (g_fx.numLights >= kFxMaxLights || range <= 0.0f) return;
    float* p = g_fx.lightPos[g_fx.numLights];
    float* c = g_fx.lightCol[g_fx.numLights];
    p[0] = pos[0]; p[1] = pos[1]; p[2] = pos[2]; p[3] = range;
    c[0] = color[0]; c[1] = color[1]; c[2] = color[2]; c[3] = 1.0f;
    ++g_fx.numLights;
}

extern "C" void MetalFx_AddShockwave(float cx, float cy, float e1x, float e1y, float e2x, float e2y, float amplitude, float relWidth, float life)
{
    if (g_fx.numWaves >= kFxMaxWaves) return;
    float* w = g_fx.wave[g_fx.numWaves * 3];
    w[0] = cx; w[1] = cy; w[2] = amplitude; w[3] = relWidth;
    w[4] = e1x; w[5] = e1y; w[6] = e2x; w[7] = e2y;
    w[8] = life; w[9] = w[10] = w[11] = 0.0f;
    ++g_fx.numWaves;
}
