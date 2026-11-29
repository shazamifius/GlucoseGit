struct Pose {
    // x, y, largeur, hauteur, en pixels d'ecran.
    boite: vec4<f32>,
    // L'opacite, l'angle en radians, les pixels nets (1 ou 0, fiche 214), les niveaux de gris
    // (1 ou 0, fiche 215).
    reglage: vec4<f32>,
    // La fenetre de la source que ce quad montre, en fractions : u0, v0, largeur, hauteur.
    // (0, 0, 1, 1) est la texture entiere ; un recadrage la resserre (RECADRAGE-1).
    fenetre: vec4<f32>,
    // Ce que le filtre a le droit de lire : u et v minimaux, puis maximaux (BORDURES-4).
    bornes: vec4<f32>,
};

// `lot` : les premières poses du tampon sont celles d'une image passée, et la similitude les mène à
// celle-ci (LOT-1). Une image complète n'en a aucune.
struct Ecran { taille: vec2<f32>, rapport: f32, lot: u32, translation: vec2<f32>, _r: vec2<f32> };

@group(0) @binding(0) var<storage, read> poses: array<Pose>;
@group(0) @binding(1) var<uniform> ecran: Ecran;
@group(0) @binding(2) var filtre: sampler;
@group(1) @binding(0) var source: texture_2d<f32>;

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) opacite: f32,
    @location(2) @interpolate(flat) bornes: vec4<f32>,
    @location(3) @interpolate(flat) net: f32,
    @location(4) @interpolate(flat) gris: f32,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Sortie {
    let coins = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0),
    );
    let c = coins[v];
    let p = poses[i];
    // La rotation se fait autour du CENTRE de la photo, comme le modele la definit.
    let demi = vec2<f32>(p.boite.z, p.boite.w) * 0.5;
    let centre = vec2<f32>(p.boite.x, p.boite.y) + demi;
    let ecart = (c - vec2<f32>(0.5, 0.5)) * vec2<f32>(p.boite.z, p.boite.w);
    let a = p.reglage.y;
    let tourne = vec2<f32>(
        ecart.x * cos(a) - ecart.y * sin(a),
        ecart.x * sin(a) + ecart.y * cos(a),
    );
    var e = centre + tourne;
    if (i < ecran.lot) {
        e = e * ecran.rapport + ecran.translation;
    }
    var s: Sortie;
    s.position = vec4<f32>(e.x / ecran.taille.x * 2.0 - 1.0, 1.0 - e.y / ecran.taille.y * 2.0, 0.0, 1.0);
    // Le coin du quad se lit dans la fenetre de la source, et non dans la texture entiere :
    // c'est ainsi qu'un recadrage ne coute rien -- la carte echantillonne un sous-rectangle,
    // et aucun pixel n'est ecrit hors de la boite.
    s.uv = p.fenetre.xy + c * p.fenetre.zw;
    s.opacite = p.reglage.x;
    s.bornes = p.bornes;
    s.net = p.reglage.z;
    s.gris = p.reglage.w;
    return s;
}

@fragment
fn fs(e: Sortie) -> @location(0) vec4<f32> {
    // Premultiplie : la meme loi que `Melange::Composer` du noyau, pour que les deux voies
    // composent de la meme facon.
    // Les bords de la fenetre se prolongent, comme ceux de la texture (BORDURES-4) : le
    // filtre ne lit jamais ce que le recadrage a retire.
    var uv = clamp(e.uv, e.bornes.xy, e.bornes.zw);
    // En pixels nets (fiche 214), le centre du texel le plus proche : le filtre lisse n'y lit
    // que lui — le `PlusProche` du processeur. La texture n'a qu'un niveau, et une photo de
    // l'atlas y tient à des texels entiers : sa grille est celle de la texture.
    if (e.net > 0.5) {
        let d = vec2<f32>(textureDimensions(source));
        uv = (floor(uv * d) + 0.5) / d;
    }
    var c = textureSample(source, filtre, uv);
    // En niveaux de gris (fiche 215), le gris de même clarté : la loi de `couleur::gris` du
    // noyau — déprémultiplié, la luminance Y en lumière linéaire, réencodé, reprémultiplié.
    if (e.gris > 0.5 && c.a > 0.0) {
        let y = dot(lineaire(c.rgb / c.a), vec3<f32>(0.2126, 0.7152, 0.0722));
        c = vec4<f32>(vec3<f32>(encode(y) * c.a), c.a);
    }
    return c * e.opacite;
}

// Un canal sRGB ramené à la lumière (IEC 61966-2-1), puis l'inverse.
fn lineaire(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn encode(y: f32) -> f32 {
    let v = clamp(y, 0.0, 1.0);
    return select(1.055 * pow(v, 1.0 / 2.4) - 0.055, 12.92 * v, v <= 0.0031308);
}
