@group(0) @binding(0) var<uniform> size: vec4<u32>; // Width, height, thumbnail side, storage encoding
@group(0) @binding(1) var<storage, read> source: array<u32>;
@group(0) @binding(2) var<storage, read_write> picture: array<u32>;

fn sample_pixel(x: u32, y: u32) -> vec4<f32> {
    let i = y * size.x + x;
    if size.w == 0u {
        return vec4<f32>(vec3<f32>(bitcast<f32>(source[i])), 1.0);
    }
    if size.w == 2u {
        let base = 4u * i;
        return bitcast<vec4<f32>>(vec4<u32>(source[base], source[base + 1u], source[base + 2u], source[base + 3u]));
    }
    let lo = source[2u * i];
    let hi = source[2u * i + 1u];
    return vec4<f32>(f32(lo & 65535u), f32(lo >> 16u), f32(hi & 65535u), f32(hi >> 16u)) / 65535.0;
}

// Use the same area reduction as the graph's host thumbnails. Integer bounds
// split a boundary texel between adjacent cells even at non-integral ratios.
fn thumbnail_pixel(pos: vec2<u32>, extent: vec2<u32>) -> vec4<f32> {
    let start = pos * size.xy;
    let end = start + size.xy;
    let first = start / extent;
    let limit = (end - vec2<u32>(1u)) / extent + vec2<u32>(1u);
    var total = vec4<f32>(0.0);
    for (var y = first.y; y < limit.y; y++) {
        let sy = y * extent.y;
        let wy = min(end.y, sy + extent.y) - max(start.y, sy);
        var row = vec4<f32>(0.0);
        for (var x = first.x; x < limit.x; x++) {
            let sx = x * extent.x;
            let wx = min(end.x, sx + extent.x) - max(start.x, sx);
            row += sample_pixel(x, y) * f32(wx);
        }
        total += row * f32(wy);
    }
    return total / (f32(size.x) * f32(size.y));
}

@compute @workgroup_size(8, 8)
fn thumbnail(@builtin(global_invocation_id) id: vec3<u32>) {
    let extent = min(size.xy, vec2<u32>(size.z));
    if any(id.xy >= extent) { return; }
    let rgba = vec4<u32>(clamp(thumbnail_pixel(id.xy, extent), vec4<f32>(0.0), vec4<f32>(1.0)) * 255.0 + 0.5);
    picture[id.y * extent.x + id.x] = rgba.r | (rgba.g << 8u) | (rgba.b << 16u) | (rgba.a << 24u);
}
