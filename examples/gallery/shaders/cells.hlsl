// Red cells adrift in a vessel, a whole scene in one box. Each is marched by itself between where a ray enters and leaves
// the ball around it, so most pixels only look at one or two. `focus` is how far away they are sharp, `look` moves the
// eye, and `photo` is a picture that shines on them.
struct Params { float time; float focus; float2 look; float photo; };

// How far a cell's surface is, `r` from its axis and `h` above its middle: a ring with a thin disc in it
float cell_at(float r, float h) {
    float ring = length(float2(r - 0.66, h)) - 0.30;
    float2 in_disc = float2(max(r - 0.60, 0.0), max(abs(h) - 0.03, 0.0));
    float disc = length(in_disc) - 0.08;
    float mixed = saturate(0.5 + 0.5 * (disc - ring) / 0.22);
    return lerp(disc, ring, mixed) - 0.22 * mixed * (1.0 - mixed);
}

float cell(float3 p, float3 axis) {
    float h = dot(p, axis);
    return cell_at(length(p - axis * h), h);
}

// The plasma behind them, brighter where the vessel goes on
float3 plasma(float2 q, float2 look) {
    float2 away = (q - float2(0.75, -0.25) - look * 0.15) * float2(0.55, 0.85);
    float3 c = lerp(float3(0.055, 0.016, 0.040), float3(0.42, 0.055, 0.085), exp(-1.6 * dot(away, away)));
    return c + float3(0.50, 0.20, 0.13) * exp(-9.0 * dot(away, away));
}

float4 shade(Pixel p, Params u) {
    // Up is up here, and the box is two high
    float2 q = (p.at - p.size * 0.5) / p.size.y * float2(2.0, -2.0);
    float wide = p.size.x / p.size.y;
    float3 eye = float3(u.look * 0.9, 0.0);
    float3 ray = normalize(float3(q * 0.50 - u.look * 0.10, 1.0));
    float3 back = plasma(q, u.look);
    float3 sum = float3(0.0, 0.0, 0.0);
    float left = 1.0;
    float pixel = 1.0 / p.size.y;
    float3 key = normalize(float3(-0.55, 0.75, -0.55)), rim = normalize(float3(0.75, 0.15, 0.70));

    // From the front, so what's behind something solid needn't be looked at
    for (int i = 0; i < 42; i++) {
        float n = float(i) + 0.5;
        // Spread evenly without a pattern: multiples of the golden ratio and its cousins
        float a = frac(n * 0.6180340 + 0.12), b = frac(n * 0.4142136 + 0.55), c = frac(n * 0.7320508);
        float far = 3.0 + 19.0 * pow(n / 42.0, 1.25);
        float reach = far * 0.50 * wide + 1.6;
        float x = frac(a + u.time * (0.030 + 0.016 * b) * 6.0 / reach) * 2.0 * reach - reach;
        float y = (b * 2.0 - 1.0) * (far * 0.50 + 0.25) + 0.16 * sin(u.time * 0.5 + n * 2.4);
        float3 to_cell = eye - float3(x, y, far);

        float along = -dot(to_cell, ray);
        float beside = dot(to_cell, to_cell) - along * along;
        // How wide a point there is smeared, in what's seen from the eye
        float blur = pixel + 0.30 * abs(1.0 / u.focus - 1.0 / far);
        float ball = 1.0 + blur * far;
        if (along < 0.0 || beside > ball * ball) continue;

        float turn = c * 6.2831853 + u.time * (0.22 + 0.25 * a), tilt = 0.5 + 2.1 * b + 0.35 * sin(u.time * 0.31 + n);
        float3 axis = float3(sin(tilt) * cos(turn), cos(tilt), sin(tilt) * sin(turn));
        float half_way = sqrt(ball * ball - beside);
        float t = along - half_way, end = along + half_way, near = 1.0, near_t = along;
        for (int k = 0; k < 48 && t < end; k++) {
            float d = cell(to_cell + ray * t, axis);
            if (d < near) { near = d; near_t = t; }
            if (d < 0.003) break;
            t += max(d * 0.95, 0.010);
        }
        if (near < 0.003) {
            // Inside, how deep, which makes the edge of a blurred one see-through on both sides
            for (int j = 1; j <= 5; j++) near = min(near, cell(to_cell + ray * (near_t + 0.10 * float(j)), axis));
        } else {
            // Past it: between two steps it may have been nearer
            for (float by = 0.10; by > 0.004; by *= 0.5) {
                float before = cell(to_cell + ray * (near_t - by), axis), after = cell(to_cell + ray * (near_t + by), axis);
                if (min(before, after) < near) near_t += before < after ? -by : by;
                near = min(near, min(before, after));
            }
        }
        float cover = smoothstep(-1.0, 1.0, -near / max(blur * far, 1e-4));
        if (cover < 0.004) continue;

        float3 at = to_cell + ray * near_t;
        float h = dot(at, axis), r = max(length(at - axis * h), 1e-4);
        float dr = cell_at(r + 0.01, h) - cell_at(r - 0.01, h), dh = cell_at(r, h + 0.01) - cell_at(r, h - 0.01);
        float3 normal = normalize((at - axis * h) / r * dr + axis * dh + 1e-5);
        float facing = saturate(-dot(normal, ray));

        float light = saturate((dot(normal, key) + 0.30) / 1.30);
        // It's thin in the middle, where the light behind comes through
        float thin = 1.0 - smoothstep(0.0, 0.62, r);
        float3 color = lerp(float3(0.130, 0.004, 0.018), float3(0.860, 0.060, 0.075), light * light);
        color += float3(0.50, 0.07, 0.05) * thin * (0.35 + 0.65 * saturate(dot(ray, rim)));
        // Around the edge from the light at the end of the vessel
        color += float3(1.00, 0.30, 0.20) * pow(1.0 - facing, 3.5) * (0.14 + 0.86 * saturate(dot(normal, rim)));
        // Wet: the picture and a lamp in it, soft where it isn't sharp
        float3 mirrored = ray - normal * (2.0 * dot(ray, normal));
        float3 seen = image(uint(u.photo), mirrored.xy * float2(0.35, -0.35) + 0.5, 4.0).rgb;
        color += seen * (0.05 + 0.40 * pow(1.0 - facing, 4.0));
        float sharp = saturate(1.0 - blur * 22.0);
        color += float3(1.0, 0.86, 0.80) * pow(saturate(dot(mirrored, key)), lerp(7.0, 48.0, sharp)) * lerp(0.10, 0.62, sharp);
        // Plasma between it and the eye
        color = lerp(back, color, exp(-0.075 * (far - 3.0)));

        sum += left * cover * color;
        left *= 1.0 - cover;
        if (left < 0.01) break;
    }
    float3 whole = sum + left * back;
    // Darker towards the corners
    float2 corner = p.uv - 0.5;
    whole *= 1.0 - 0.55 * dot(corner, corner);
    return float4(saturate(whole), 1.0);
}
