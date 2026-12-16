// Text strokes share the CPU's spatial bins. Each entry points at the
// segment start, delta, squared length and reciprocal squared length.
fn text_coverage(position: vec2f, tile: bool) -> f32 {
    let cell_size = bitcast<vec2f>(vec2u(b[0], b[1]));
    let radius = bitcast<f32>(b[2]);
    let side = b[3];
    let cell = min(vec2u(position / cell_size), vec2u(side - 1u));
    let bin = 4u + cell.y * side + cell.x;
    let size = vec2f(settings.size.xy);
    var best = 0.0;
    let end = min(b[bin + 1u], arrayLength(&b));
    for (var entry = b[bin]; entry < end; entry++) {
        let index = b[entry];
        let start = bitcast<vec2f>(vec2u(b[index], b[index + 1u]));
        let delta = bitcast<vec2f>(vec2u(b[index + 2u], b[index + 3u]));
        var p = position - start;
        if tile {
            // Rust rounds half-tile offsets away from zero.
            let periods = abs(p / size);
            let whole = floor(periods);
            let nearest = whole + select(vec2f(0.0), vec2f(1.0), periods - whole >= vec2f(0.5));
            p -= sign(p) * nearest * size;
        }
        let length_squared = bitcast<f32>(b[index + 4u]);
        let inverse = bitcast<f32>(b[index + 5u]);
        let products = fma(p, delta, vec2f(0.0));
        let numerator = products.x + products.y;
        let estimate = numerator * inverse;
        // Correct reciprocal multiplication before clamping to the endpoints.
        let error = fma(-estimate, length_squared, numerator);
        let t = clamp(fma(error, inverse, estimate), 0.0, 1.0);
        let d = p - fma(delta, vec2f(t), vec2f(0.0));
        let squared = fma(d, d, vec2f(0.0));
        let distance_to_stroke = sqrt(squared.x + squared.y);
        best = max(best, radius - distance_to_stroke + 0.5);
        if best >= 1.0 { return 1.0; }
    }
    return best;
}

fn text_pixel(pos: vec2u, i: u32) -> vec4f {
    let tile = settings.operation.y != 0u;
    let background = raster_background(i);
    let ink = text_coverage(vec2f(pos) + 0.5, tile);
    return fma(vec4f(1.0 - ink), background, vec4f(ink));
}
