struct BoxNode { lo: vec4<f32>, hi: vec4<f32>, span: vec4<u32> }
struct Vertex { position: vec4<f32>, normal: vec4<f32>, tangent: vec4<f32>, uv: vec4<f32> }
struct Ray { origin: vec3<f32>, direction: vec3<f32> }
struct Hit { distance: f32, triangle: u32, weights: vec3<f32> }

@group(0) @binding(0) var<uniform> p: array<vec4<f32>, 39>;
@group(0) @binding(1) var<storage, read> boxes: array<BoxNode>;
@group(0) @binding(2) var<storage, read> vertices: array<Vertex>;
@group(0) @binding(3) var<storage, read> triangles: array<vec4<u32>>;
@group(0) @binding(4) var frame: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(5) var map_sampler: sampler;
@group(0) @binding(6) var env_sampler: sampler;
@group(0) @binding(7) var env_map: texture_2d<f32>;
@group(0) @binding(8) var base_map: texture_2d<f32>;
@group(0) @binding(9) var normal_map: texture_2d<f32>;
@group(0) @binding(10) var rough_map: texture_2d<f32>;
@group(0) @binding(11) var metal_map: texture_2d<f32>;
@group(0) @binding(12) var ao_map: texture_2d<f32>;
@group(0) @binding(13) var emissive_map: texture_2d<f32>;
@group(0) @binding(14) var opacity_map: texture_2d<f32>;
@group(0) @binding(15) var height_map: texture_2d<f32>;

const PI = 3.141592653589793;
const MISSED = 0xffffffffu;

fn flag(bit: u32) -> bool { return (u32(p[7].w) & (1u << bit)) != 0u; }
fn has_map(bit: u32) -> bool { return (u32(p[10].w) & (1u << bit)) != 0u; }
fn norm(value: vec3<f32>) -> vec3<f32> {
    let square = dot(value, value);
    if (square > 1e-20) { return value * inverseSqrt(square); }
    return vec3(0.0);
}
fn max_channel(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)); }
fn gray(c: vec4<f32>) -> f32 { return dot(c.rgb, vec3(0.2126, 0.7152, 0.0722)); }

fn camera_ray(ndc: vec2<f32>) -> Ray {
    let inverse = mat4x4(p[0], p[1], p[2], p[3]);
    let a = inverse * vec4(ndc, 0.0, 1.0);
    let b = inverse * vec4(ndc, 1.0, 1.0);
    return Ray(a.xyz / a.w, norm(b.xyz / b.w - a.xyz / a.w));
}

fn box_hit(node: BoxNode, ray: Ray, reach: f32) -> bool {
    var near = 0.0;
    var far = reach;
    for (var axis = 0u; axis < 3u; axis++) {
        let origin = ray.origin[axis];
        let direction = ray.direction[axis];
        if (abs(direction) < 1e-12) {
            if (origin < node.lo[axis] || origin > node.hi[axis]) { return false; }
        } else {
            let a = (node.lo[axis] - origin) / direction;
            let b = (node.hi[axis] - origin) / direction;
            near = max(near, min(a, b));
            far = min(far, max(a, b));
        }
        if (near > far) { return false; }
    }
    return true;
}

fn closest(ray: Ray, reach: f32) -> Hit {
    var hit = Hit(reach, MISSED, vec3(0.0));
    var i = 0u;
    while (i < u32(p[31].z)) {
        let node = boxes[i];
        if (!box_hit(node, ray, hit.distance)) {
            i = node.span.z;
            continue;
        }
        i += 1u;
        for (var t = node.span.x; t < node.span.y; t++) {
            let corner = triangles[t].xyz;
            let a = vertices[corner.x].position.xyz;
            let ab = vertices[corner.y].position.xyz - a;
            let ac = vertices[corner.z].position.xyz - a;
            let cross_dir = cross(ray.direction, ac);
            let det = dot(ab, cross_dir);
            if (abs(det) < 1e-12) { continue; }
            let away = ray.origin - a;
            let u = dot(away, cross_dir) / det;
            // Match the CPU ray test so adjacent triangles meet at a shared edge.
            let edge = 1e-5;
            if (u < -edge || u > 1.0 + edge) { continue; }
            let cross_away = cross(away, ab);
            let v = dot(ray.direction, cross_away) / det;
            if (v < -edge || u + v > 1.0 + edge) { continue; }
            let distance = dot(ac, cross_away) / det;
            if (distance > 0.0 && distance < hit.distance) {
                hit = Hit(distance, t, vec3(1.0 - u - v, u, v));
            }
        }
    }
    return hit;
}

fn tone(x: vec3<f32>) -> vec3<f32> {
    if (!flag(5u)) { return clamp(x, vec3(0.0), vec3(1.0)); }
    let y = x * 0.6;
    return clamp((y * (y * 2.51 + 0.03)) / (y * (y * 2.43 + 0.59) + 0.14), vec3(0.0), vec3(1.0));
}

fn srgb(x: vec3<f32>) -> vec3<f32> {
    let c = clamp(x, vec3(0.0), vec3(1.0));
    return select(1.055 * pow(c, vec3(1.0 / 2.4)) - 0.055, 12.92 * c, c <= vec3(0.0031308));
}

fn background(ndc: vec2<f32>, ray: Ray) -> vec3<f32> {
    if (p[15].w == 1.0) { return p[15].rgb; }
    var color = vec3(0.0);
    if (p[15].w == 0.0) {
        let edge = clamp(length(ndc) * 0.75, 0.0, 1.0);
        color = vec3(mix(p[16].x, p[16].y, edge * edge * (3.0 - 2.0 * edge)));
    } else if (flag(6u)) {
        color = environment(ray.direction, 0.0) * p[4].w;
    }
    if (flag(0u)) { return srgb(tone(color)); }
    if (p[16].w == 1.0) { return tone(color); }
    return color;
}

fn trace(ndc: vec2<f32>) -> vec3<f32> {
    var ray = camera_ray(ndc);
    let miss = background(ndc, ray);
    let exposure = select(p[4].w, 1.0, flag(0u) || p[16].w == 1.0);
    var reach = 3.4e38;
    if (flag(4u)) {
        let near = max(0.0, p[6].z);
        let far = max(near, p[6].w);
        if (flag(3u)) {
            let forward = p[5].xyz;
            ray.origin += forward * (near - dot(ray.origin - p[4].xyz, forward));
            reach = far - near;
        } else {
            let along = max(dot(ray.direction, p[5].xyz), 1e-4);
            ray.origin = p[4].xyz + ray.direction * (near / along);
            reach = (far - near) / along;
        }
    }
    let step = p[5].w * 1e-4;
    var accumulated = vec3(0.0);
    var through = vec3(1.0);
    var layers = 0u;
    for (var visit = 0u; visit < 96u; visit++) {
        let hit = closest(ray, reach);
        if (hit.triangle == MISSED) { break; }
        let shaded = shade(hit, ray);
        accumulated += shaded.color * exposure * shaded.opacity * through;
        through *= shaded.through;
        if (max_channel(through) < 1e-3) { return accumulated; }
        if (shaded.opacity > 0.0) {
            layers += 1u;
            if (layers >= 8u) { break; }
        }
        ray.origin += ray.direction * (hit.distance + step);
        reach -= hit.distance + step;
    }
    return accumulated + miss * through;
}

@compute @workgroup_size(8, 8)
fn render_viewport(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = p[7].xy;
    if (any(id.xy >= vec2<u32>(size))) { return; }
    let samples = u32(p[7].z);
    var accumulated = vec3(0.0);
    for (var y = 0u; y < samples; y++) {
        for (var x = 0u; x < samples; x++) {
            let subpixel = (vec2<f32>(f32(x), f32(y)) + 0.5) / f32(samples);
            let ndc = ((vec2<f32>(id.xy) + subpixel) / size * 2.0 - 1.0) * vec2(1.0, -1.0);
            accumulated += trace(ndc);
        }
    }
    var color = accumulated / f32(samples * samples);
    if (!flag(0u)) {
        if (p[16].w != 1.0) { color = tone(color); }
        color = srgb(color);
    }
    let channel = u32(p[16].z);
    if (channel != 0u) { color = vec3(color[channel - 1u]); }
    textureStore(frame, vec2<i32>(id.xy), vec4(color, 1.0));
}
