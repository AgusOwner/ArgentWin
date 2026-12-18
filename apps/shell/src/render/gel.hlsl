// Thick, dark liquid glass that melts and drips: a card with a song's cover
// inside it, the drips hanging from it and the drops they let go, as one
// body. Its relief is worked out from a distance field, and lit by a made-up
// studio: soft boxes overhead and at the sides, and the glass' own colour.

cbuffer Gel : register(b0)
{
    float4 card;     // x, y, w, h of the card's body (w 0: drops alone)
    float4 look;     // corner radius, bevel, px per logical pixel, opacity
    float4 tone;     // the glass' colour, straight rgb; w: seconds of dripping
    float4 art;      // the cover's uv = pixel * xy + zw
    float4 counts;   // drips, drops, has a cover (0/1), shadow (px)
    float4 drips[8]; // x, centre of the bulb's y, bulb radius, neck radius
    float4 drops[8]; // x, y, radius, stretch
};

Texture2D cover : register(t0);
SamplerState linearClamp : register(s0);

float4 vs(uint id : SV_VertexID) : SV_Position
{
    float2 uv = float2((id << 1) & 2, id & 2);
    return float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float hash(float2 p)
{
    float3 q = frac(float3(p.xyx) * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return frac((q.x + q.y) * q.z);
}

float noise(float2 p)
{
    float2 i = floor(p);
    float2 f = p - i;
    f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    return lerp(lerp(hash(i), hash(i + float2(1.0, 0.0)), f.x),
                lerp(hash(i + float2(0.0, 1.0)), hash(i + float2(1.0, 1.0)), f.x), f.y);
}

float smoothMin(float a, float b, float k)
{
    float h = max(k - abs(a - b), 0.0) / max(k, 1.0e-3);
    return min(a, b) - h * h * k * 0.25;
}

float roundedBox(float2 p, float4 r, float radius)
{
    float2 h = r.zw * 0.5;
    float2 q = abs(p - (r.xy + h)) - h + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

// A rope down to `b` (radius rb), flaring up to `ra` at `top`, over `flare`
// pixels, where it comes out of the card; it has no end above.
float rope(float2 p, float2 b, float ra, float rb, float top, float flare)
{
    float t = saturate((p.y - top) / flare);
    float wide = lerp(ra, rb, 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t));
    return length(float2(p.x - b.x, max(p.y - b.y, 0.0))) - wide;
}

// Distance to the liquid (x), how thick it is there (y): the bevel on the
// card, the whole radius on a drip, so each is round all the way; and the
// distance to the card alone (z).
float3 field(float2 p)
{
    float u = look.z;
    float d = 1.0e4;
    float weight = 1.0e-5;
    float thick = 0.0;
    float own = 1.0e4;
    if (card.z > 0.0)
    {
        // The card's foot sags: the liquid gathers there before it drips.
        float foot = smoothstep(card.y + card.w - 40.0 * u, card.y + card.w, p.y);
        float across = (p.x - card.x) / card.z;
        float sag = u * foot * (3.5 * sin(across * 9.0 + 0.6 + tone.w * 0.25)
            + 2.5 * sin(across * 17.0 - tone.w * 0.18));
        d = roundedBox(float2(p.x, p.y - sag), card, look.x);
        own = d;
        float w = exp(-max(d + 4.0 * u, 0.0) / (5.0 * u));
        weight += w;
        thick += w * look.y;
    }
    int n = (int)counts.x;
    [loop]
    for (int i = 0; i < n; i++)
    {
        float4 s = drips[i];
        float top = card.y + card.w;
        float neck = rope(p, s.xy, s.z * 1.7, s.w, top - 2.0 * u, max((s.y - top) * 0.75, s.z));
        float bulb = length((p - s.xy) * float2(1.0, 0.9)) - s.z;
        float one = smoothMin(neck, bulb, s.z * 0.9);
        // Nothing of it above the card's foot.
        one += 60.0 * u * smoothstep(top - 8.0 * u, top - 40.0 * u, p.y);
        float below = smoothstep(card.y + card.w - 6.0 * u, card.y + card.w + 26.0 * u, p.y);
        float w = exp(-max(one + 2.0 * u, 0.0) / (3.0 * u)) * below * 4.0;
        // As thick as it is wide here.
        float wide = lerp(s.w, s.z, smoothstep(s.y - s.z * 3.4, s.y, p.y));
        weight += w;
        thick += w * wide * 1.12;
        // The card's corners between two drips are wide arcs.
        d = smoothMin(d, one, 26.0 * u);
    }
    int m = (int)counts.y;
    [loop]
    for (int j = 0; j < m; j++)
    {
        float4 s = drops[j];
        float2 q = p - s.xy;
        // A tear: longer, and thinner above, the faster it falls.
        float up = saturate(-q.y / (s.z * (1.0 + s.w * 2.0)));
        q.x /= lerp(1.0, 0.45, up * saturate(s.w));
        q.y /= q.y < 0.0 ? 1.0 + s.w * 1.6 : 1.0;
        float one = length(q) - s.z;
        float w = exp(-max(one, 0.0) / (2.0 * u)) * 4.0;
        weight += w;
        thick += w * s.z;
        d = smoothMin(d, one, 5.0 * u);
    }
    return float3(d, thick / weight, own);
}

// How far into the thick liquid that gathers along the card's edge `p` is:
// negative in it, positive on the clear pane. Its edge is a slow, wrinkled
// coast, wider at the corners.
float coast(float2 p, float d)
{
    if (card.z <= 0.0)
        return -100.0;
    float u = look.z;
    float2 q = (p - card.xy) / (card.z * 0.5);
    float2 bent = q + 0.9 * float2(noise(q * 1.3 + 2.2), noise(q * 1.3 + 7.7));
    float rough = noise(bent * 1.9 + 3.1) * 0.8 + noise(bent * 4.1 + 1.7) * 0.2;
    float2 mid = card.xy + card.zw * 0.5;
    float2 corner = card.zw * 0.5 - abs(p - mid);
    float near = exp(-length(max(corner, 0.0)) / (card.z * 0.2));
    float wide = card.z * (0.012 + 0.34 * max(rough - 0.5, 0.0) + near * 0.5 * max(rough - 0.1, 0.0));
    // Beside the words it keeps to the edge.
    float down = (p.y - card.y) / card.w;
    float words = smoothstep(0.48, 0.6, down) * (1.0 - smoothstep(0.93, 1.0, down));
    float most = card.z * 0.05;
    wide = lerp(wide, most * (1.0 - exp(-wide / most)), words);
    return -d - wide - 2.0 * u;
}

// The relief: how high the surface stands at `p`.
float relief(float2 p)
{
    float u = look.z;
    float3 f = field(p);
    float t = saturate(-f.x / max(f.y, 1.0));
    float round = sqrt(max(1.0 - (1.0 - t) * (1.0 - t), 0.0)) * f.y;
    if (card.z <= 0.0)
        return round;
    float in_card = 1.0 - smoothstep(card.y + card.w - 14.0 * u, card.y + card.w + 4.0 * u, p.y);
    float c = coast(p, f.z);
    float film = smoothstep(3.5 * u, -3.5 * u, c);
    // Folds in it, as in thick glass poured and cooled.
    float2 q = (p - card.xy) / (card.z * 0.42);
    float fold = noise(q * 1.7 + 1.8 * noise(q * 1.2 + 4.0)) * 0.8 + noise(q * 3.9 + 9.0) * 0.2;
    return round + in_card * film * u * (4.0 + 44.0 * fold);
}

float band(float x, float at, float wide, float soft)
{
    return smoothstep(at - wide - soft, at - wide, x) * (1.0 - smoothstep(at + wide, at + wide + soft, x));
}

float3 hueless(float3 c)
{
    return dot(c, float3(0.2126, 0.7152, 0.0722)).xxx;
}

// What the glass mirrors in the direction `r` (y down).
float3 studio(float3 r, float3 glow, float3 pale)
{
    float3 c = glow * (0.05 + 0.25 * smoothstep(0.2, 1.0, r.y));
    // The soft box overhead, with a dark bar across it.
    float top = band(-r.y, 0.66, 0.16, 0.06) * smoothstep(-0.95, -0.2, r.x + 0.4);
    c += float3(1.0, 1.0, 1.0) * top * 0.95;
    // Tall lamps at both sides.
    c += pale * band(-r.x, 0.78, 0.09, 0.07) * 0.9;
    c += pale * band(r.x, 0.86, 0.06, 0.08) * 0.7;
    // The floor, lit in the glass' colour.
    c += pale * band(r.y, 0.82, 0.08, 0.1) * 0.36;
    // A grey wall between, so the dark glass has form.
    c += lerp(hueless(glow), pale, 0.5) * band(-r.y, 0.3, 0.14, 0.14) * 0.3;
    return c;
}

float4 shade(float2 p)
{
    float u = look.z;
    float3 f = field(p);
    float d = f.x;
    float inside = saturate(0.5 - d);
    // Its shadow, coloured by the light that went through it.
    float3 hue = tone.rgb;
    float4 under = float4(0.0, 0.0, 0.0, 0.0);
    if (inside < 1.0 && counts.w > 0.0)
    {
        float away = field(p - float2(0.0, counts.w * 0.35)).x;
        float cast = pow(saturate(1.0 - away / counts.w), 2.0) * 0.42;
        under = float4(hue * 0.12 * cast, cast);
        float halo = pow(saturate(1.0 - d / (counts.w * 0.45)), 2.5) * 0.17;
        under = float4(hue * halo, halo * 0.5) + under * (1.0 - halo * 0.5);
    }
    if (inside <= 0.0)
        return under;

    float e = max(0.75, 0.6 * u);
    // Three heights around, in a loop: written out they take the compiler
    // many times longer.
    float3 high = 0.0;
    [loop]
    for (int k = 0; k < 3; k++)
    {
        float3 which = float3(k == 0 ? 1.0 : 0.0, k == 1 ? 1.0 : 0.0, k == 2 ? 1.0 : 0.0);
        high += which * relief(p + e * which.yz);
    }
    float2 slope = (high.yz - high.x) / e;
    float3 n = normalize(float3(-slope, 1.0));
    float3 pale = lerp(hue, float3(1.0, 1.0, 1.0), 0.62);
    float3 r = float3(2.0 * n.z * n.xy, 2.0 * n.z * n.z - 1.0);

    bool body = card.z > 0.0;
    float below = body ? smoothstep(card.y + card.w - 12.0 * u, card.y + card.w + 10.0 * u, p.y) : 1.0;
    float c = coast(p, f.z);
    float film = max(smoothstep(2.5 * u, -2.5 * u, c), below);
    float depth = saturate(-d / max(f.y, 1.0));

    // The clear pane: the cover, darker towards the words at its foot.
    float3 pane = hue * 0.05;
    if (body)
    {
        float down = saturate((p.y - card.y) / card.w);
        float3 seen = lerp(hue * 0.22, hue * 0.03, down);
        if (counts.z > 0.5)
        {
            float2 at = (p + n.xy * 16.0 * u * film - n.xy * 8.0 * u * (1.0 - depth)) * art.xy + art.zw;
            seen = cover.SampleLevel(linearClamp, at, 0.0).rgb;
            float luma = dot(seen, float3(0.2126, 0.7152, 0.0722));
            // Seen through coloured glass.
            seen = lerp(seen, luma * lerp(hue, float3(1.0, 1.0, 1.0), 0.3) * 1.25, 0.16) * 0.88;
        }
        float dusk = smoothstep(0.34, 0.74, down);
        pane = lerp(seen, hue * 0.035, dusk * 0.95);
        pane = lerp(pane, hue * 0.02, 0.2);
    }
    // The thick liquid: deep, with the light it gathers at the far side.
    float3 deep = lerp(hue * 0.08, pane * 0.4 + hue * 0.06, body ? 0.55 * (1.0 - below) : 0.0);
    float gathers = pow(saturate(dot(n.xy, normalize(float2(0.35, 0.94)))), 1.6);
    deep += hue * gathers * (0.14 + 0.2 * below * (1.0 - depth));
    deep += hue * 0.16 * pow(1.0 - n.z, 1.5);
    float3 inner = lerp(pane, deep, film);

    float fresnel = 0.05 + 0.95 * pow(1.0 - n.z, 2.2);
    float mirror = saturate(fresnel * (0.75 + 0.4 * film) + 0.2 * film * smoothstep(0.004, 0.08, 1.0 - n.z));
    float3 lit = inner * (1.0 - mirror * 0.6) + studio(r, hue, pale) * mirror;
    // Sparks where the light is straight on.
    float spark = pow(saturate(dot(n, normalize(float3(-0.42, -0.62, 0.66)))), 90.0);
    float glint = pow(saturate(dot(n, normalize(float3(0.5, 0.45, 0.74)))), 60.0);
    lit += float3(1.0, 1.0, 1.0) * spark * 0.85 * film + pale * glint * 0.35 * film;
    // Light bent twice inside a drip: thin lines that follow its outline,
    // strongest low and to the left, and a soft core between them.
    float lines = band(depth, 0.3, 0.035, 0.05) + 0.5 * band(depth, 0.52, 0.02, 0.05);
    float side = saturate(0.35 - 0.75 * n.x + 0.35 * n.y);
    lit += lerp(pale, float3(1.0, 1.0, 1.0), 0.3) * lines * side * below * 0.55;
    lit += lerp(hueless(hue), hue, 0.55) * below * smoothstep(0.45, 1.0, depth) * 0.1;
    // The bright thread along the coast and the wet line on the very edge.
    if (body)
    {
        float thread = exp(-abs(c) / (0.7 * u)) * (1.0 - below);
        lit += pale * thread * 0.22;
    }
    float rim = exp(-pow((d + 1.6 * u) / (0.9 * u), 2.0));
    float facing = 0.45 + 0.55 * abs(dot(normalize(slope + 1.0e-4), normalize(float2(0.5, 0.86))));
    lit += lerp(pale, float3(1.0, 1.0, 1.0), 0.5) * rim * 0.5 * facing;
    lit = saturate(lit);
    // Thick glass hides nearly all of what is behind it; a drip less.
    float solid = lerp(0.97, 0.88 + 0.1 * (1.0 - depth), below);
    float a = saturate(max(solid, max(lit.r, max(lit.g, lit.b))));
    return float4(lit * a, a) * inside + under * (1.0 - a * inside);
}

float4 ps(float4 pos : SV_Position) : SV_Target
{
    // Four looks per pixel: the reflections are finer than one.
    static const float2 at[4] = {
        float2(-0.125, -0.375), float2(0.375, -0.125), float2(0.125, 0.375), float2(-0.375, 0.125)
    };
    float3 f = field(pos.xy);
    if (f.x > counts.w * 1.4 + 1.0)
        return float4(0.0, 0.0, 0.0, 0.0);
    // One look is enough for the shadow and for the flat, clear pane.
    float u = look.z;
    bool plain = f.x > 1.5 || (-f.x > f.y + 1.0 && -f.x > card.z * 0.3);
    int looks = plain ? 1 : 4;
    float4 sum = 0.0;
    [loop]
    for (int k = 0; k < looks; k++)
        sum += shade(pos.xy + (plain ? float2(0.0, 0.0) : at[k]));
    return sum / looks * look.w;
}
