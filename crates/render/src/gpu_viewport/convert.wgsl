@group(0) @binding(0) var<uniform> map_info: vec4<u32>;
@group(0) @binding(1) var<storage, read> pixels: array<u32>;
@group(0) @binding(2) var map: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn unpack_map(@builtin(global_invocation_id) p: vec3<u32>) {
    if (any(p.xy >= map_info.xy)) { return; }
    let index = p.y * map_info.x + p.x;
    var result: vec4<f32>;
    if (map_info.z == 0u) {
        result = vec4(vec3(bitcast<f32>(pixels[index])), 1.0);
    } else if (map_info.z == 2u) {
        let i = index * 4u;
        let rgba = bitcast<vec4<f32>>(vec4(pixels[i], pixels[i+1u], pixels[i+2u], pixels[i+3u]));
        result = clamp(rgba, vec4(-65504.0), vec4(65504.0));
    } else {
        result = vec4(unpack2x16unorm(pixels[index * 2u]), unpack2x16unorm(pixels[index * 2u + 1u]));
    }
    textureStore(map, vec2<i32>(p.xy), result);
}
