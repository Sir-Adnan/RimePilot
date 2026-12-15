#version 330 core
// gl_FragCoord.y starts at the top of Slint's TopLeft texture.
uniform vec3 frame; // physical width, height, phase in radians
uniform vec3 tint;
out vec4 color;

float kernel(float d) {
    return 1.0 - smoothstep(0.0, 1.0, abs(d));
}

float silk(vec2 bounds, float count, float strength) {
    float scale = clamp(frame.y / 205.0, 0.85, 2.4);
    vec2 d = bounds * frame.y - gl_FragCoord.y;
    if (min(d.x,d.y) > 7.0*scale || max(d.x,d.y) < -7.0*scale) return 0.0;
    float keep = 1.0;
    for (int i=0; i<2; ++i) {
        keep *= 1.0 - strength * 0.12 * kernel(d[i] / (7.0 * scale));
        keep *= 1.0 - strength * kernel(d[i] / (1.15 + 0.67 * scale));
    }
    // Only strands intersecting this pixel need evaluation. At a crossing
    // all strands can contribute, including when both edges coincide.
    float spacing = max(abs(d.y-d.x) / count, 0.00001);
    float start = min(d.x,d.y);
    float radius = 0.96 + 0.46 * scale;
    float energy = strength * clamp(spacing / scale, 0.15, 1.0) * 0.58;
    float last = min(count-1.0, floor((radius-start) / spacing));
    for (float i=max(1.0,ceil((-radius-start) / spacing)); i<=last; i+=1.0)
        keep *= 1.0 - energy * kernel((start + i*spacing) / radius);
    return 1.0-keep;
}

void main() {
    float u = gl_FragCoord.x / frame.x;
    float light = kernel((u-0.76)/0.27);
    float shade = kernel((u-0.49)/0.48);
    float lift = cos(frame.z);
    vec2 t = 6.28318530718 * (u * vec2(1.42,0.97) + sin(frame.z)*vec2(0.077,-0.09));
    vec2 back = vec2(0.46,0.67+0.05*lift) + vec2(0.31,0.33)*sin(t.x + vec2(0.36,-0.88));
    vec2 front = vec2(0.48,0.55-0.045*lift) + 0.40*sin(t.y + vec2(-0.52,0.42));
    float b = silk(front, 24.0, min(1.0,0.38 + 0.49*light + 0.23*shade));
    float a = silk(back, 28.0, 0.12 + 0.49*shade) * (1.0-b);
    // FemtoVG imports borrowed RGBA textures as straight alpha.
    float white = (a*0.04 + b*(0.13+0.43*light))/max(0.00001,a+b);
    color = vec4(mix(tint,vec3(1.0),white),a+b);
}
