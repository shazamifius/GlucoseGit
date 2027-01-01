// Ce que garde la lueur de cette carte quand une fenetre est allumee (fiche 723) : la loi de `renderer/essais/lampe.rs`.
fn laisse(lampe: vec4<f32>, portee: f32, carte: vec4<f32>) -> f32 {
    // Aucune lampe, ou une lueur sans carte.
    if portee <= 0.0 || carte.z < carte.x {
        return 1.0;
    }
    let e = abs(lampe - carte);
    if max(max(e.x, e.y), max(e.z, e.w)) < 1.0 {
        return 0.0;
    }
    let loin = max(max(lampe.xy - carte.zw, carte.xy - lampe.zw), vec2<f32>(0.0));
    return mix(0.3, 1.0, smoothstep(0.0, portee, length(loin)));
}
