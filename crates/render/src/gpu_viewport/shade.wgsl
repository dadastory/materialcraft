struct Shaded { color: vec3<f32>, opacity: f32, through: vec3<f32> }
struct Surface {
    n: vec3<f32>, v: vec3<f32>, bitangent: vec3<f32>, point: vec3<f32>, face: vec3<f32>,
    base: vec3<f32>, roughness: f32, metalness: f32, ao: f32,
}

fn env_direction(d: vec3<f32>) -> vec3<f32> {
    let sin_y = p[13].x;
    let cos_y = p[13].y;
    return vec3(d.x * cos_y + d.z * sin_y, d.y, -d.x * sin_y + d.z * cos_y);
}

fn environment(d: vec3<f32>, rough: f32) -> vec3<f32> {
    let direction = env_direction(d);
    let uv = vec2(atan2(direction.z, direction.x) / (2.0 * PI), acos(clamp(direction.y, -1.0, 1.0)) / PI);
    return textureSampleLevel(env_map, env_sampler, uv, rough * p[31].w).rgb;
}

fn irradiance(normal: vec3<f32>) -> vec3<f32> {
    let n = env_direction(normal);
    let x = n.x;
    let y = n.y;
    let z = n.z;
    let basis = array(0.282095, 0.488603 * y, 0.488603 * z, 0.488603 * x, 1.092548 * x * y, 1.092548 * y * z,
        0.315392 * (3.0 * z * z - 1.0), 1.092548 * x * z, 0.546274 * (x * x - y * y));
    var color = vec3(0.0);
    for (var i = 0u; i < 9u; i++) { color += p[17u + i].rgb * basis[i]; }
    return max(vec3(0.0), color);
}

fn reflectance(ior: f32) -> f32 {
    let i = max(ior, 1.0);
    let r = (i - 1.0) / (i + 1.0);
    return r * r;
}

fn fifth(x: f32) -> f32 { let x2 = x * x; return x2 * x2 * x; }

fn direct(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, diffuse: vec3<f32>, f0: vec3<f32>, rough: f32) -> vec3<f32> {
    let ndl = dot(n, l);
    if (ndl <= 0.0) { return vec3(0.0); }
    let ndv = max(dot(n, v), 1e-4);
    let midway = norm(v + l);
    let ndh = max(dot(n, midway), 0.0);
    let vdh = max(dot(v, midway), 0.0);
    let a2 = max(rough * rough * rough * rough, 1e-4);
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    let d = a2 / (PI * denom * denom);
    let k = (rough + 1.0) * (rough + 1.0) / 8.0;
    let g = ndl / (ndl * (1.0 - k) + k) * ndv / (ndv * (1.0 - k) + k);
    let f = f0 + (1.0 - f0) * fifth(1.0 - vdh);
    return ((1.0 - f) * diffuse / PI + f * (d * g / (4.0 * ndv * ndl))) * ndl;
}

fn arrived(surface: Surface, index: u32) -> vec3<f32> {
    let light = p[26u + index * 2u];
    let direction = norm(light.xyz - surface.point);
    if (light.w == 0.0 || dot(surface.face, direction) <= 0.0) { return vec3(0.0); }
    return direction;
}

fn classic(surface: Surface) -> vec3<f32> {
    let s = surface;
    let highlights = p[16].w == 3.0;
    let env = select(0.0, 1.0, flag(6u));
    let gloss = p[14].w;
    var color = (irradiance(s.n) * env + p[14].rgb) * s.base * s.ao;
    if (highlights && flag(6u)) {
        color += environment(reflect(-s.v, s.n), 1.0 - gloss) * p[30].rgb * s.ao;
    }
    for (var index = 0u; index < 2u; index++) {
        let direction = arrived(s, index);
        let light = p[27u + index * 2u].rgb;
        let facing = max(dot(s.n, direction), 0.0);
        color += s.base * light * facing / PI;
        if (highlights) { color += p[30].rgb * light * pow(max(dot(s.n, norm(s.v + direction)), 0.0), 2.0 + gloss * gloss * 256.0) * facing; }
    }
    return color;
}

fn physical(s: Surface) -> vec3<f32> {
    let ndv = clamp(dot(s.n, s.v), 1e-4, 1.0);
    let metallic = s.metalness;
    let rough = s.roughness;
    let glossy = p[16].w == 4.0;
    var f0 = select(mix(reflectance(p[13].z) * p[11].rgb * p[11].w, s.base * p[11].w, metallic), p[30].rgb, glossy);
    if (p[38].x > 0.0) {
        let ior = max(p[38].z, 1.0);
        let inside = sqrt(max(1.0 - (1.0 - ndv * ndv) / (ior * ior), 0.0));
        let path = (2.0 * ior * max(p[38].y, 0.0) * inside) * 2.0 * PI;
        f0 *= mix(vec3(1.0), 1.0 + cos(path / vec3(0.65, 0.53, 0.46)), p[38].x);
    }
    let transmitted = p[37].w * (1.0 - metallic);
    let scattering = mix(s.base, p[32].rgb, p[32].w);
    let flattening = 1.0 + p[13].w * (0.5 * (1.0 - ndv) - 0.25);
    let diffuse = scattering * (1.0 - metallic) * (1.0 - transmitted) * flattening * select(1.0, 1.0 - max_channel(f0), glossy);
    var color = p[14].rgb * diffuse * s.ao;
    if (flag(6u)) {
        let across = cross(cross(s.bitangent, s.v), s.bitangent);
        let bent = norm(mix(s.n, across, p[33].w * min(rough * 5.0, 1.0)));
        let mirror = reflect(-s.v, bent);
        let r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
        let a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
        let scale_bias = vec2(-1.04, 1.04) * a004 + r.zw;
        let specular = environment(mirror, rough) * (f0 * scale_bias.x + scale_bias.y * select(max(p[11].w, metallic), 1.0, glossy));
        let ambient = irradiance(s.n);
        color += (ambient * diffuse + specular) * s.ao;
        if (p[32].w > 0.0) {
            color += irradiance(-s.n) * p[32].rgb * p[33].rgb * p[32].w * 0.35 * (1.0 - metallic) * s.ao;
        }
        if (p[34].w > 0.0) {
            let edge = pow(1.0 - ndv, 1.0 + 4.0 * (1.0 - p[36].w));
            color += ambient * p[34].rgb * p[34].w * edge * s.ao;
        }
    }
    for (var index = 0u; index < 2u; index++) {
        color += direct(s.n, s.v, arrived(s, index), diffuse, f0, rough) * p[27u + index * 2u].rgb;
    }
    let coat = p[35].w;
    if (coat > 0.0) {
        let coat_f0 = reflectance(p[36].x);
        let fresnel = (coat_f0 + (1.0 - coat_f0) * fifth(1.0 - ndv)) * coat;
        let coat_rough = clamp(p[36].y, 0.02, 1.0);
        color *= mix(vec3(1.0), p[35].rgb, coat) * (1.0 - fresnel) * (1.0 - 0.18 * coat * p[36].z);
        if (flag(6u)) { color += environment(reflect(-s.v, s.face), coat_rough) * fresnel * s.ao; }
        for (var index = 0u; index < 2u; index++) {
            color += direct(s.face, s.v, arrived(s, index), vec3(0.0), vec3(coat_f0), coat_rough) * p[27u + index * 2u].rgb * coat;
        }
    }
    return color;
}

fn parallax(uv: vec2<f32>, view: vec3<f32>) -> vec2<f32> {
    if (p[31].x <= 0.0 || view.z <= 1e-3) { return uv; }
    let across = vec2(-view.x, view.y) / view.z * p[31].x * p[6].xy;
    var shifted = uv - across * (1.0 - clamp(p[31].y, 0.0, 1.0));
    for (var step = 0u; step < 24u; step++) {
        if (gray(textureSampleLevel(height_map, map_sampler, shifted, 0.0)) >= 1.0 - f32(step) / 24.0) { break; }
        shifted += across / 24.0;
    }
    return shifted;
}

fn shade(hit: Hit, ray: Ray) -> Shaded {
    let indices = triangles[hit.triangle].xyz;
    let a = vertices[indices.x];
    let b = vertices[indices.y];
    let c = vertices[indices.z];
    let outward = cross(b.position.xyz - a.position.xyz, c.position.xyz - a.position.xyz);
    if (flag(1u) && dot(outward, ray.direction) > 0.0) { return Shaded(vec3(0.0), 0.0, vec3(1.0)); }
    let w = hit.weights;
    var nrm = norm(a.normal.xyz * w.x + b.normal.xyz * w.y + c.normal.xyz * w.z);
    if (dot(nrm, ray.direction) > 0.0) { nrm = -nrm; }
    let tangent = norm(a.tangent.xyz * w.x + b.tangent.xyz * w.y + c.tangent.xyz * w.z);
    let tan = norm(tangent - nrm * dot(nrm, tangent));
    let bit = cross(nrm, tan) * select(1.0, -1.0, a.tangent.w < 0.0);
    let v = -ray.direction;
    var uv = (a.uv.xy * w.x + b.uv.xy * w.y + c.uv.xy * w.z) * p[6].xy;
    if (flag(7u) && has_map(7u)) { uv = parallax(uv, vec3(dot(v, tan), dot(v, bit), dot(v, nrm))); }
    var base = vec4(p[8].rgb, 1.0);
    if (has_map(0u)) { base = textureSampleLevel(base_map, map_sampler, uv, 0.0); }
    var alpha = base.a * p[9].z;
    if (has_map(6u)) { alpha = gray(textureSampleLevel(opacity_map, map_sampler, uv, 0.0)); }
    alpha = clamp(alpha, 0.0, 1.0);
    if (flag(0u)) { return Shaded(vec3(alpha), 1.0, vec3(0.0)); }
    let opacity = select(1.0, alpha, flag(2u));
    var emission = p[12].rgb * p[12].w;
    if (has_map(5u)) {
        emission = textureSampleLevel(emissive_map, map_sampler, uv, 0.0).rgb * select(1.0, p[12].w, p[12].w > 0.0);
    }
    let base_weighted = base.rgb * p[8].w;
    if (p[16].w == 1.0) { return Shaded(base_weighted + emission, opacity, vec3(1.0 - opacity)); }
    var roughness = select(p[9].x, 1.0 - p[14].w, p[16].w == 3.0 || p[16].w == 4.0);
    var metalness = p[9].y;
    var ao = p[9].w;
    if (has_map(2u)) { roughness = gray(textureSampleLevel(rough_map, map_sampler, uv, 0.0)); }
    if (has_map(3u)) { metalness = gray(textureSampleLevel(metal_map, map_sampler, uv, 0.0)); }
    if (has_map(4u)) { ao = gray(textureSampleLevel(ao_map, map_sampler, uv, 0.0)); }
    var stored = p[10].rgb;
    if (has_map(1u)) { stored = textureSampleLevel(normal_map, map_sampler, uv, 0.0).rgb; }
    let t = stored * 2.0 - 1.0;
    var n = norm(tan * t.x - bit * t.y * p[30].w + nrm * max(t.z, 0.05));
    if (dot(n, v) < 0.0) { n = nrm; }
    var face = norm(outward);
    if (dot(face, nrm) < 0.0) { face = -face; }
    let surface = Surface(n, v, bit, ray.origin + ray.direction * hit.distance, face, base_weighted,
        clamp(roughness, 0.02, 1.0), clamp(metalness, 0.0, 1.0), clamp(ao, 0.0, 1.0));
    if (p[16].w == 2.0 || p[16].w == 3.0) {
        return Shaded(classic(surface) + emission, opacity, vec3(1.0 - opacity));
    }
    let transmitted = p[37].rgb * p[37].w * (1.0 - surface.metalness);
    return Shaded(physical(surface) + emission, opacity, vec3(1.0 - opacity) + transmitted * opacity);
}
