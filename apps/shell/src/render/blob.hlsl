// The shell's surface: the frame around the screen smoothly merged with
// every open drawer, plus a soft shadow cast into the hole where windows
// show. Mirrors argentwin_core::sdf; keep the two in step.

cbuffer Scene : register(b0)
{
    float4 inner;        // hole: x, y, w, h (physical pixels)
    float4 params;       // hole radius, smoothing, shadow size, shadow alpha
    float4 surfaceColor; // premultiplied
    float4 shadowColor;  // straight rgb
    float4 counts;       // x: blob count, y: outline width (px), z: how much the frame shares the glass of an open panel (0-1)
    float4 glass;        // x: wallpaper behind (0/1), y: tint over it
    float4 cover;        // wallpaper uv = pixel * xy + zw
    float4 outlineColor; // straight rgb, a = strength (0: none)
    float4 neonColor;    // straight rgb, a = strength (0: none)
    float4 neonParams;   // x: tube width (px), y: glow reach (px)
    float4 liquid;       // x: liquid glass (0/1), y: bezel (px), z: depth (px), w: blur (px)
    float4 liquidTint;   // x: tint 0-1, y: dark theme (0/1), z: opacity, w: lone lens (0/1)
    float4 behindCover;  // behind uv = pixel * xy + zw
    float4 liquidHas;    // x: sharp wallpaper, y: picture of what is behind, z: how much the frame tints, w: the frame is only its edge (0/1)
    float4 liquidFrame;  // x: how much the theme's colour fills the frame (0-1), y: the frame blurs what is behind (0/1), z: a window fills the hole (0/1), w: the veil of a panel that shows live what is behind it (0: none does)
    float4 corners[4];   // the colour beside each corner of the hole, as it shows on the screen: straight rgb, a: known (0/1); top left, top right, bottom left, bottom right
    float4 blobs[24];    // x, y, w, h
    float4 blobRadii[24];// radius in x
};

Texture2D wallpaper : register(t0);
// What is behind the window (apps included), taken as the panel opened.
Texture2D behind : register(t1);
SamplerState linearClamp : register(s0);

struct VsOut
{
    float4 pos : SV_Position;
};

VsOut vs(uint id : SV_VertexID)
{
    // One triangle covering the whole viewport.
    float2 uv = float2((id << 1) & 2, id & 2);
    VsOut o;
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    return o;
}

float roundedBox(float2 p, float4 r, float radius)
{
    float2 h = r.zw * 0.5;
    float rr = clamp(radius, 0.0, min(h.x, h.y));
    float2 q = abs(p - (r.xy + h)) - h + rr;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - rr;
}

// 1 between the hole's rounded corners and the square ones around them:
// a maximized window is square and fills that square, so its corners are
// there, under the frame. Whatever the frame is made of, they must not show
// through it, or the window pokes out of the hole's curve.
float squareCorner(float2 p)
{
    if (inner.z <= 0.0 || inner.w <= 0.0)
        return 0.0;
    float square = roundedBox(p, inner, 0.0);
    float hole = roundedBox(p, inner, params.x);
    // Without a picture of the wallpaper to put there it is the theme's
    // colour, dark triangles on a bare desktop: only over such a window.
    float there = max(max(liquidHas.x, glass.x), liquidFrame.z);
    return saturate(0.5 - square) * smoothstep(-0.5, 0.5, hole) * there;
}

// The colour the screen has beside the hole's corner nearest to `p`.
float4 beside(float2 p)
{
    float2 middle = inner.xy + inner.zw * 0.5;
    return corners[(p.x > middle.x ? 1 : 0) + (p.y > middle.y ? 2 : 0)];
}

// `c` (premultiplied) over something opaque where `corner` says, so nothing
// behind the shell shows there: the wallpaper; without a picture of it, the
// colour beside it on the screen, or the surface's.
float4 backed(float4 c, float2 p, float corner, bool hasWallpaper)
{
    float gap = (1.0 - c.a) * corner;
    if (gap <= 0.0)
        return c;
    float3 tint = surfaceColor.a > 0.0 ? surfaceColor.rgb / surfaceColor.a : surfaceColor.rgb;
    float4 near = beside(p);
    float3 under = hasWallpaper
        ? wallpaper.SampleLevel(linearClamp, p * cover.xy + cover.zw, 0.0).rgb
        : (near.a > 0.5 ? near.rgb : tint);
    return float4(c.rgb + under * gap, c.a + gap);
}

float smoothMin(float a, float b, float k)
{
    if (k <= 0.0)
        return min(a, b);
    float h = max(k - abs(a - b), 0.0) / k;
    return min(a, b) - h * h * k * 0.25;
}

// Signed distance to the whole surface: the frame and every bubble on it.
float field(float2 p)
{
    float d = (inner.z > 0.0 && inner.w > 0.0) ? -roundedBox(p, inner, params.x)
        : (liquidTint.w > 0.5 ? 1.0e4 : -1.0e4);
    int count = (int)counts.x;
    [loop]
    for (int b = 0; b < count; b++)
    {
        d = smoothMin(d, roundedBox(p, blobs[b], blobRadii[b].x), params.y);
    }
    return d;
}

static const float2 TAPS[8] = {
    float2(1.0, 0.0), float2(0.707, 0.707), float2(0.0, 1.0), float2(-0.707, 0.707),
    float2(-1.0, 0.0), float2(-0.707, -0.707), float2(0.0, -1.0), float2(0.707, -0.707)
};

float3 soft(Texture2D t, float2 uv, float2 texel, float blur)
{
    float lod = max(log2(max(blur, 1.0)) - 0.5, 0.0);
    float3 sum = t.SampleLevel(linearClamp, uv, lod).rgb * 2.0;
    [unroll]
    for (int k = 0; k < 8; k++)
    {
        sum += t.SampleLevel(linearClamp, uv + TAPS[k] * texel * blur, lod).rgb;
    }
    return sum / 10.0;
}

// Where to look in the picture of what is behind: it was taken with the
// frame on it, so never out where the frame and its line of light are.
float2 unframed(float2 p, float margin)
{
    if (inner.z <= 0.0 || inner.w <= 0.0)
        return p;
    margin = min(margin, min(inner.z, inner.w) * 0.5);
    float2 q = clamp(p, inner.xy + margin, inner.xy + inner.zw - margin);
    // Mirrored, not stretched.
    return q * 2.0 - p;
}

// The picture behind the glass at pixel `p`: the windows inside the frame
// (`window` = 1), the wallpaper under the frame itself.
float3 through(float2 p, float blur, float window)
{
    float3 wall = 0.0;
    float3 apps = 0.0;
    [branch]
    if (window < 0.999)
        wall = soft(wallpaper, p * cover.xy + cover.zw, cover.xy, blur);
    [branch]
    if (window > 0.001)
        apps = soft(behind, unframed(p, 4.0 + blur) * behindCover.xy + behindCover.zw, behindCover.xy, blur);
    return lerp(wall, apps, window);
}

// How much of a drawer's glass the frame carries on with at `p`, `hole`
// pixels into the frame: all of it along the edge the drawer comes out of,
// fading to the sides and across a wide bar, so the two meet with no seam.
float carried(float2 p, float hole)
{
    if (hole < -3.0 || hole > 40.0 || inner.z <= 0.0 || inner.w <= 0.0)
        return 0.0;
    float2 q = clamp(p, inner.xy + 4.0, inner.xy + inner.zw - 4.0);
    float d = 1.0e4;
    int count = (int)counts.x;
    [loop]
    for (int b = 0; b < count; b++)
    {
        if (blobs[b].z > 0.0 && blobs[b].w > 0.0)
            d = min(d, roundedBox(q, blobs[b], 0.0));
    }
    return (1.0 - smoothstep(-4.0, params.y + 8.0, d)) * (1.0 - smoothstep(10.0, 40.0, hole));
}

// 1 where a drawer makes the surface's edge, 0 where it is only the frame's
// own, around the windows; `d` is the whole surface's distance.
float drawn(float2 p, float d)
{
    if (inner.z <= 0.0 || inner.w <= 0.0)
        return 1.0;
    return smoothstep(0.0, 6.0, -roundedBox(p, inner, params.x) - d);
}

// What is behind (`a` of it) with the tint and the solid colour of one kind
// of glass over it: a drawer's or the frame's. Premultiplied.
float4 toned(float3 seen, float a, float clash, float carries, float bare, float solid, float3 ink)
{
    // Tint, only as strong as the words on the glass need. Even the clearest
    // one keeps them readable; the bare frame carries none and stays clear.
    float needs = clash * lerp(liquidHas.z, 1.0, carries);
    float words = max(carries, liquidHas.z);
    float tint = saturate((liquidTint.x * 0.6
        + max(liquidTint.x, 0.22 * words) * 2.7 * needs) * (1.0 - bare));
    a *= 1.0 - bare;
    float4 result = float4(seen * a, a);
    result = float4(ink * tint, tint) + result * (1.0 - tint);
    return float4(surfaceColor.rgb * solid, solid) + result * (1.0 - solid);
}

// Liquid glass. A pane with a rounded (squircle) bevel: light entering the
// bevel bends by Snell's law, so the picture behind is squeezed along the
// edge and clear in the middle. Where nothing needs softening the middle is
// not a picture at all but a real hole in the window: what is behind shows
// live. Premultiplied.
float4 liquidGlass(float2 p, float d)
{
    float bezel = max(liquid.y, 1.0);
    float x = saturate(-d / bezel);
    float2 n = float2(0.0, 0.0);
    [branch]
    if (x < 1.0)
    {
        float2 g = float2(field(p + float2(1.0, 0.0)) - field(p - float2(1.0, 0.0)),
                          field(p + float2(0.0, 1.0)) - field(p - float2(0.0, 1.0)));
        n = g / max(length(g), 1.0e-4);
    }
    float k = 1.0 - x;
    float k4 = k * k * k * k;
    float flank = max(1.0 - k4, 1.0e-3);
    float slope = min(k * k * k / pow(flank, 0.75), 6.0);
    float lean = slope / sqrt(1.0 + slope * slope);
    float bend = asin(lean) - asin(lean / 1.5);
    float travel = (pow(flank, 0.25) * bezel * 0.5 + liquid.z) * tan(bend);

    float hole = (inner.z > 0.0 && inner.w > 0.0) ? roundedBox(p, inner, params.x) : -1.0e4;
    // A clear frame is no glass at all but for its edge.
    float clear = liquidHas.w * (1.0 - liquidTint.w);
    // A clear frame has no glass to carry a drawer's on with: there it would
    // be a stain on the bar, so the drawer ends on the windows' line.
    float within = lerp(smoothstep(3.0, -3.0, hole), smoothstep(0.5, -0.5, hole), clear) * drawn(p, d);
    // 1 on a drawer, 0 on the frame, between them where they meet.
    float panel = max(within, carried(p, hole) * max(liquidHas.y, step(0.001, liquidFrame.w)) * (1.0 - clear));
    // Never the picture of the windows where a window's square corner is.
    float corner = squareCorner(p);
    float window = liquidHas.y * max(panel, 1.0 - liquidHas.x) * (1.0 - corner);
    float blur = liquid.w * lerp(0.3, 1.0, x) * lerp(0.4, 1.0, liquidHas.y * panel);
    // The frame and the bar are one flat sheet from the screen's edge to the
    // windows: no bevel along them, only the line around the windows.
    // Only drawers and lone panes are thick.
    float raised = max(panel * drawn(p, d), liquidTint.w);
    float frosted = liquidFrame.y * (1.0 - max(panel, liquidTint.w));
    travel *= raised;
    blur = lerp(lerp(liquid.w * 0.4, blur, raised), liquid.w * 3.0, frosted);
    // Each colour bends a little differently: a hint of a prism at the rim.
    float3 seen;
    [branch]
    if (travel > 0.75)
    {
        seen.r = through(p - n * travel * 0.94, blur, window).r;
        seen.g = through(p - n * travel, blur, window).g;
        seen.b = through(p - n * travel * 1.07, blur, window).b;
    }
    else
    {
        seen = through(p, blur, window);
    }
    // Glass carries colour: a little richer than what is behind.
    float grey = dot(seen, float3(0.2126, 0.7152, 0.0722));
    seen = saturate(lerp(float3(grey, grey, grey), seen, 1.18));
    // A live middle where there is no picture of the windows.
    float live = liquidHas.x * (1.0 - smoothstep(0.5, 1.0, x));
    // Not a live hole either where a window's square corner is: the
    // wallpaper's picture covers it.
    live = lerp(live, liquidHas.x, corner);
    live = lerp(live, liquidHas.x, frosted);
    // What is behind, close to the ink's brightness or not.
    float3 wide = window > 0.5
        ? behind.SampleLevel(linearClamp, unframed(p, 32.0) * behindCover.xy + behindCover.zw, 5.0).rgb
        : wallpaper.SampleLevel(linearClamp, p * cover.xy + cover.zw, 5.0).rgb;
    float luma = dot(wide, float3(0.2126, 0.7152, 0.0722))
        * max(liquidHas.x, liquidHas.y);
    bool dark = liquidTint.y > 0.5;
    float clash = dark ? smoothstep(0.2, 0.75, luma) : 1.0 - smoothstep(0.25, 0.8, luma);
    float3 ink = dark ? surfaceColor.rgb * 0.6 : lerp(surfaceColor.rgb, float3(1.0, 1.0, 1.0), 0.6);
    float bare = clear * (1.0 - panel) * (1.0 - corner);
    // Each kind of glass whole, then one over into the other: mixing their
    // parts instead leaves a pale line where they meet.
    float lone = liquidTint.w;
    float4 result = toned(seen, lerp(live, 1.0, liquidHas.y), clash, max(liquidHas.y, lone),
        0.0, 0.0, ink);
    // A panel with no picture behind it lets everything through live, as it
    // moves, under a veil its words read on.
    float veiled = liquidFrame.w * (1.0 - lone);
    result = float4(ink * veiled, veiled) + result * (1.0 - veiled);
    [branch]
    if (panel < 0.999)
    {
        // The frame and the bar as solid as asked for.
        float4 frame = toned(seen, live, clash, lone, clear,
            liquidFrame.x * (1.0 - lone), ink);
        // A moving wallpaper has no picture to blur or to judge the words
        // by: a light veil of the theme's colour stands for the glass.
        float veil = (1.0 - liquidHas.x) * (1.0 - clear) * lerp(0.22, 0.45, liquidFrame.y);
        frame = float4(ink * veil, veil) * (1.0 - frame.a) + frame;
        // Nothing of a clear frame shows, but over a wallpaper as bright as
        // its words they get a shade, fading out before the windows.
        float scrim = bare * clash * 0.55 * smoothstep(0.0, 2.0 * bezel, hole);
        frame = float4(ink * scrim, scrim) + frame * (1.0 - scrim);
        // While a panel is open the bar and the frame are of its very glass:
        // one sheet, with no change of colour where they meet.
        result = lerp(frame, result, max(panel, counts.z * (1.0 - lone)));
    }
    // A pane with no picture at all behind it (a moving wallpaper, which
    // shows through live) keeps its words readable with a veil.
    float plain = lone * (1.0 - max(liquidHas.x, liquidHas.y)) * max(liquidFrame.w, 0.26);
    result = float4(ink * plain, plain) + result * (1.0 - plain);
    // A see-through frame still hides the square corners of a maximized
    // window behind its round ones: there the desktop is put back under it.
    [branch]
    if (lone < 0.5 && liquidHas.x > 0.5 && inner.z > 0.0 && inner.w > 0.0)
    {
        float wedge = saturate(hole + 0.5) * saturate(0.5 - roundedBox(p, inner, 0.0));
        float3 desk = wallpaper.SampleLevel(linearClamp, p * cover.xy + cover.zw, 0.0).rgb;
        result += float4(desk, 1.0) * wedge * (1.0 - result.a);
    }
    // Over a moving wallpaper there is no picture to put back: the colour
    // the frame shows right beside the corner, glass and all.
    [branch]
    if (lone < 0.5 && corner > 0.0 && liquidHas.x < 0.5)
    {
        float4 near = beside(p);
        result = lerp(result, float4(near.rgb, 1.0), corner * near.a * (1.0 - panel));
    }

    // Light: a bright hairline on the edge that faces it and on the one
    // opposite, where it leaves the glass, and a soft sheen on the bevel.
    float facing = dot(n, normalize(float2(-0.55, -0.83)));
    float edge = saturate(1.0 - abs(-d - 1.1) / 1.3);
    float glint = edge * (0.16 + 0.84 * pow(abs(facing), 2.5) * (facing > 0.0 ? 1.0 : 0.7));
    float sheen = k4 * (0.05 + 0.2 * facing * facing);
    // The windows' frame keeps its line of light, and nothing else.
    glint = max(glint, edge * 0.4 * (1.0 - raised));
    // Past a drawer too, where a clear frame ends it, unless they share it.
    glint = max(glint, saturate(1.0 - abs(hole - 1.1) / 1.3) * 0.4 * clear * (1.0 - counts.z) * smoothstep(2.0, 6.0, -d));
    float shine = saturate(glint * 0.85 + sheen * raised);
    result = float4(shine, shine, shine, shine) + result * (1.0 - shine);
    // The far side of the bevel, a touch darker: thickness.
    float shade = saturate(1.0 - abs(x - 0.35) / 0.35) * 0.10 * (dark ? 1.0 : 0.6) * step(0.001, k) * raised;
    return float4(result.rgb * (1.0 - shade), result.a + shade * (1.0 - result.a));
}

float4 ps(VsOut i) : SV_Target
{
    float2 p = i.pos.xy;
    float d = field(p);
    float inside = saturate(0.5 - d);
    [branch]
    if (liquid.x > 0.5)
    {
        float4 pane = float4(0.0, 0.0, 0.0, 0.0);
        [branch]
        if (d < 0.5)
            pane = liquidGlass(p, d);
        float away = saturate(d / max(params.z, 1.0));
        float cast = params.w * (1.0 - away) * (1.0 - away) * step(0.0, d)
            * (1.0 - max(liquidHas.w, liquidFrame.y * (1.0 - drawn(p, d))) * (1.0 - liquidTint.w));
        float4 glassy = pane * inside + float4(shadowColor.rgb * cast, cast) * (1.0 - inside);
        if (neonColor.a > 0.0)
        {
            float tube = saturate(1.0 - abs(d) / max(neonParams.x, 0.5));
            // Glass carries the light inwards too.
            float halo = exp(-abs(d) / max(neonParams.y, 1.0)) * (d > 0.0 ? 0.45 : 0.6)
                // A clear frame keeps only the line of light.
                * (1.0 - liquidHas.w * (1.0 - liquidTint.w));
            float n = saturate(tube + halo) * neonColor.a;
            float3 lit = lerp(neonColor.rgb, float3(1.0, 1.0, 1.0), tube * 0.35);
            glassy = float4(lit * n, n) + glassy * (1.0 - n);
        }
        glassy = backed(glassy, p, squareCorner(p) * inside, liquidHas.x > 0.5);
        return glassy * liquidTint.z;
    }
    float4 surface = surfaceColor;
    if (glass.x > 0.5)
    {
        // Frosted glass: the blurred wallpaper under the surface colour.
        float3 behind = wallpaper.Sample(linearClamp, p * cover.xy + cover.zw).rgb;
        float3 tint = surfaceColor.a > 0.0 ? surfaceColor.rgb / surfaceColor.a : surfaceColor.rgb;
        surface = float4(lerp(behind, tint, glass.y), 1.0);
    }
    // A thin line along the surface's edge, inside it, so the frame and the
    // drawers stand out from dark windows and wallpapers.
    float ring = saturate(d + counts.y + 0.5) * outlineColor.a;
    surface = float4(outlineColor.rgb * ring, ring) + surface * (1.0 - ring);
    float fall = saturate(d / max(params.z, 1.0));
    float shadow = params.w * (1.0 - fall) * (1.0 - fall) * step(0.0, d);
    float4 result = surface * inside + float4(shadowColor.rgb * shadow, shadow) * (1.0 - inside);
    // The neon frame: a lit tube along the whole edge (the frame and every
    // bubble merged with it), its glow falling off into the windows' area.
    if (neonColor.a > 0.0)
    {
        float tube = saturate(1.0 - abs(d) / max(neonParams.x, 0.5));
        float halo = exp(-max(d, 0.0) / max(neonParams.y, 1.0)) * step(-0.5, d);
        float n = saturate(tube + halo * 0.45) * neonColor.a;
        float3 lit = lerp(neonColor.rgb, float3(1.0, 1.0, 1.0), tube * 0.35);
        result = float4(lit * n, n) + result * (1.0 - n);
    }
    return backed(result, p, squareCorner(p) * inside, glass.x > 0.5);
}
