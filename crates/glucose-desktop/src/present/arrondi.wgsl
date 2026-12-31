// La loi des rectangles arrondis de `glucose_core::membrane_forme`, recopiee fonction pour
// fonction, en f32 et dans le meme ordre : la membrane et la brume d'une carte la lisent toutes
// deux (fiche 73). Un seul texte, pose devant chaque nuanceur qui l'emploie.

// `Arrondi::distance` : depuis les BORDS, pour rester juste quand le centre est tres loin.
fn distance(b: vec4<f32>, r: f32, p: vec2<f32>) -> f32 {
    let qx = max(b.x - p.x, p.x - b.z) + r;
    let qy = max(b.y - p.y, p.y - b.w) + r;
    return length(max(vec2<f32>(qx, qy), vec2<f32>(0.0))) + min(max(qx, qy), 0.0) - r;
}

// **Le creux d'une forme** : un rectangle dont tous les points sont a `m` au moins A L'INTERIEUR du
// bord d'un arrondi. Sur la diagonale d'un coin, rentrer de `i` met a `r - sqrt(2) (r - i)` du bord :
// il faut donc `i = r - (r - m) / sqrt(2)`, et jamais moins de `m`. Ses bords tombent sur des
// frontieres de pixels, vers l'interieur : aucun centre de pixel n'est sur une arete.
// Sans place pour lui, il est vide : replie sur le bas de `e`, l'enveloppe qu'on dessine.
fn creux(b: vec4<f32>, r: f32, m: f32, e: vec4<f32>) -> vec4<f32> {
    let i = max(m, r - (r - m) * 0.70710678);
    let c = clamp(
        vec4<f32>(ceil(b.xy + vec2<f32>(i)), floor(b.zw - vec2<f32>(i))),
        e.xyxy,
        e.zwzw,
    );
    if c.x < c.z && c.y < c.w {
        return c;
    }
    return vec4<f32>(e.x, e.w, e.z, e.w);
}

// **Le sommet `v` (0 a 23) de l'anneau** entre une enveloppe `e` et son creux `c` : le haut et le bas
// sur toute la largeur, la gauche et la droite entre les deux. Les quatre se touchent sans se
// recouvrir : un pixel n'est compose qu'une fois. Un creux vide laisse le haut couvrir tout.
fn anneau(v: u32, e: vec4<f32>, c: vec4<f32>) -> vec2<f32> {
    let coins = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    var b = vec4<f32>(e.x, e.y, e.z, c.y);
    switch v / 6u {
        case 1u: { b = vec4<f32>(e.x, c.w, e.z, e.w); }
        case 2u: { b = vec4<f32>(e.x, c.y, c.x, c.w); }
        case 3u: { b = vec4<f32>(c.z, c.y, e.z, c.w); }
        default: {}
    }
    return mix(b.xy, b.zw, coins[v % 6u]);
}

fn couverture_d_un_plein(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

fn couverture_d_un_trait(d: f32, h: f32) -> f32 {
    return max(min(d + 0.5, h) - max(d - 0.5, -h), 0.0);
}

// `Arrondi::sur_le_bord` : le morceau du bord le plus proche, et l'abscisse depuis son debut.
fn sur_le_bord(b: vec4<f32>, r: f32, p: vec2<f32>) -> vec2<f32> {
    let a_gauche = b.x - p.x > p.x - b.z;
    let en_haut = b.y - p.y > p.y - b.w;
    let qx = max(b.x - p.x, p.x - b.z) + r;
    let qy = max(b.y - p.y, p.y - b.w) + r;
    if qx > 0.0 && qy > 0.0 {
        let c = vec2<f32>(select(b.z - r, b.x + r, a_gauche), select(b.w - r, b.y + r, en_haut));
        let v = p - c;
        var morceau = 7.0;
        var angle = atan2(-v.y, -v.x);
        if !a_gauche && en_haut {
            morceau = 1.0;
            angle = atan2(v.x, -v.y);
        } else if !a_gauche && !en_haut {
            morceau = 3.0;
            angle = atan2(v.y, v.x);
        } else if a_gauche && !en_haut {
            morceau = 5.0;
            angle = atan2(-v.x, v.y);
        }
        return vec2<f32>(morceau, r * clamp(angle, 0.0, 1.57079632679));
    }
    if qx > qy {
        if a_gauche {
            return vec2<f32>(6.0, (b.w - r) - p.y);
        }
        return vec2<f32>(2.0, p.y - (b.y + r));
    }
    if en_haut {
        return vec2<f32>(0.0, p.x - (b.x + r));
    }
    return vec2<f32>(4.0, (b.z - r) - p.x);
}
