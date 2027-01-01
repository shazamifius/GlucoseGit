// La trace d'un texte efface : la loi de `renderer/essais/trace.rs`.
fn doux(u: vec2<f32>) -> vec2<f32> {
    return smoothstep(vec2<f32>(-1.0), vec2<f32>(1.0), u);
}

// Sur une feuille claire, une teinte retient de la lumiere au lieu d'en poser : `trace::sur`.
fn sur(fond: vec3<f32>, t: vec3<f32>) -> vec3<f32> {
    if fond.r + fond.g + fond.b < 1.5 {
        return t;
    }
    return max(fond - max(t.r, max(t.g, t.b)) + t, vec3<f32>(0.0));
}

fn trace(i: u32, q: vec2<f32>, cote: vec2<f32>, clarte: f32) -> vec4<f32> {
    let force = lumieres[i].loi[0].x;
    let flou = lumieres[i].loi[0].y;
    let bord = max(doux(q / flou) + doux((cote - q) / flou) - 1.0, vec2<f32>(0.0));
    let ici = force * bord.x * bord.y;
    let loin = clamp(q.x / cote.x, 0.0, 1.0) * 0.6 + clamp(1.0 - q.y / cote.y, 0.0, 1.0) * 0.4;
    let chaud = force * max(1.0 - loin / 0.45, 0.0);
    let froid = clamp((loin - 0.25) / 0.6, 0.0, 1.0);
    let prise = 1.0 - exp(-2.2 * ici * sensible(i, 1.0 - ici, clarte));
    let fond = lumieres[i].fond.rgb;
    let nuit = mix(sur(fond, vec3<f32>(0.33, 0.21, 0.56)), sur(fond, vec3<f32>(0.10, 0.15, 0.42)), froid);
    return vec4<f32>(mix(nuit, sur(fond, vec3<f32>(0.56, 0.27, 0.16)), chaud) * prise, prise);
}
