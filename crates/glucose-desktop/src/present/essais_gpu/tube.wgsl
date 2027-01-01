// La couleur autour d'un bloc, comme un tube : la loi de `renderer/essais/tube.rs`.
fn erf(x: f32) -> f32 {
    let a = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
    return sign(x) * (1.0 - poly * exp(-a * a));
}

fn ombre(q: vec2<f32>, cote: vec2<f32>, etale: f32, sigma: f32) -> f32 {
    let s = 1.0 / (sigma * 1.41421356);
    let x = 0.5 * (erf((q.x + etale) * s) - erf((q.x - cote.x - etale) * s));
    let y = 0.5 * (erf((q.y + etale) * s) - erf((q.y - cote.y - etale) * s));
    return x * y;
}

fn tube(i: u32, q: vec2<f32>, cote: vec2<f32>) -> vec4<f32> {
    let u = clamp(q / cote, vec2<f32>(0.0), vec2<f32>(1.0));
    let serree = 0.92 * ombre(q, cote, 3.0, 12.0);
    let large = 0.64 * ombre(q, cote, 32.0, 44.0);
    let haut = mix(lumieres[i].loi[0], lumieres[i].loi[1], u.x);
    let bas = mix(lumieres[i].loi[2], lumieres[i].loi[3], u.x);
    let ici = mix(haut, bas, u.y);
    let claire = ici.rgb + (1.0 - ici.rgb) * 0.22 * serree;
    let c = clamp((claire * serree + ici.rgb * large * (1.0 - serree)) * ici.a, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(c, max(max(c.r, c.g), c.b));
}
