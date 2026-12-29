// The values given with the box, `cells` of them across and down: as a warm landscape with light on it and `lines` lines
// of the same height, or each as a tile.
struct Params { float2 cells; float lines; float soft; };

// Those outside are like the nearest at the edge
float number(float2 cell, float2 cells) {
    float2 c = clamp(cell, 0.0, cells - 1.0);
    return value(uint(c.y * cells.x + c.x + 0.5));
}

// A smooth surface through many numbers: a cubic B-spline
float smooth_number(float2 at, float2 cells) {
    float2 b = floor(at - 0.5), t = at - 0.5 - b, u = 1.0 - t;
    float2 w[4];
    w[0] = u * u * u / 6.0;
    w[1] = (4.0 + t * t * (3.0 * t - 6.0)) / 6.0;
    w[3] = t * t * t / 6.0;
    w[2] = 1.0 - w[0] - w[1] - w[3];
    float sum = 0.0;
    for (int y = 0; y < 4; y++) {
        for (int x = 0; x < 4; x++) sum += number(b + float2(float(x) - 1.0, float(y) - 1.0), cells) * w[x].x * w[y].y;
    }
    return sum;
}

// From ink over oxblood and coral to cream, each step about as much lighter as the one before
float3 heat(float v) {
    const float3 tones[6] = {
        float3(0.075, 0.050, 0.085), float3(0.235, 0.055, 0.130), float3(0.480, 0.070, 0.150),
        float3(0.790, 0.200, 0.190), float3(0.960, 0.510, 0.330), float3(1.000, 0.880, 0.720),
    };
    float at = saturate(v) * 5.0;
    int i = min(int(at), 4);
    return lerp(tones[i], tones[i + 1], at - float(i));
}

// How much of a pixel a line `wide` pixels wide covers where `h` is whole. `slope` is how much h changes in a pixel
float contour(float h, float slope, float wide) {
    return saturate(0.5 + 0.5 * wide - abs(frac(h - 0.5) - 0.5) / max(slope, 1e-4));
}

float4 land(Pixel p, Params u) {
    float2 at = p.uv * u.cells;
    float v = smooth_number(at, u.cells);
    // Up the slope, in height for a cell
    float2 up = float2(smooth_number(at + float2(0.5, 0.0), u.cells) - smooth_number(at - float2(0.5, 0.0), u.cells),
                       smooth_number(at + float2(0.0, 0.5), u.cells) - smooth_number(at - float2(0.0, 0.5), u.cells));
    float3 normal = normalize(float3(-up * 5.0, 1.0));
    float light = dot(normal, normalize(float3(-0.55, -0.70, 0.75)));
    // The warmest shine by themselves and take less of the shade
    float3 c = heat(v) * lerp(0.50 + 0.72 * saturate(light), 1.08, 0.7 * v * v);
    // A little shine where it faces the light, more on what's warm
    c += float3(1.0, 0.75, 0.6) * (0.16 * v * pow(saturate(light), 14.0));
    if (u.lines > 0.5) {
        float h = v * u.lines;
        float slope = length(up * u.cells / p.size) * u.lines;
        // Every fourth is stronger. Where the ground is flat a line would be a smear, so it fades there
        float fine = contour(h, slope, p.scale) * 0.20, strong = contour(h / 4.0, slope / 4.0, 1.4 * p.scale) * 0.38;
        c = lerp(c, float3(1.0, 0.90, 0.82), max(fine, strong) * smoothstep(0.002, 0.012, slope));
    }
    return float4(saturate(c), 1.0);
}

float4 tiles(Pixel p, Params u) {
    float2 size = p.size / u.cells, cell = floor(p.at / size);
    float gap = 1.0 * p.scale, radius = min(size.x, size.y) * 0.22;
    float2 out_by = abs(p.at - (cell + 0.5) * size) - size * 0.5 + gap + radius;
    float edge = length(max(out_by, 0.0)) + min(max(out_by.x, out_by.y), 0.0) - radius;
    return float4(lerp(heat(0.0), heat(number(cell, u.cells) * 0.94 + 0.06), saturate(0.5 - edge)), 1.0);
}

float4 shade(Pixel p, Params u) {
    if (u.soft > 0.5) return land(p, u);
    return tiles(p, u);
}
