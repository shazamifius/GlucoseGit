// La lumiere de loin (fiche 675), en trois nuanceurs que `lumiere_gpu.rs` decoupe a leurs titres.

//// ENCRE : chaque ligne eclaire la petite image, a la couverture exacte de chacun de ses points.
struct Encre {
    // Gauche, haut, droite, bas.
    boite: vec4<f32>,
    // Ce qu'elle emet, en lumiere vraie ; puis le rang de sa tuile, plus un (0 : deja a l'ecran).
    lumiere: vec4<f32>,
};
struct Reglage {
    // La taille de l'ecran, le pas de la petite image, la marge qu'elle garde autour : en pixels.
    ecran: vec4<f32>,
    // La taille de la petite image, la parole de la lumiere, une reserve.
    image: vec4<f32>,
    // Ce que compte chaque lueur, et l'exposition.
    parts: vec4<f32>,
};
@group(0) @binding(0) var<uniform> r: Reglage;
@group(0) @binding(1) var<storage, read> encres: array<Encre>;
@group(0) @binding(2) var<storage, read> tuiles: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read> ordre: array<u32>;

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) boite: vec4<f32>,
    @location(1) @interpolate(flat) lumiere: vec3<f32>,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Sortie {
    return sommet(v, encres[i]);
}

@vertex
fn vs_monde(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Sortie {
    return sommet(v, encres[ordre[i]]);
}

fn sommet(v: u32, e: Encre) -> Sortie {
    var b = e.boite;
    let rang = u32(e.lumiere.w);
    if rang != 0u {
        let t = tuiles[rang - 1u];
        b = b * t.x + vec4<f32>(t.yz, t.yz);
    }
    b = (b + vec4<f32>(r.ecran.w)) / r.ecran.z;
    // Tous les points que la ligne touche, meme du bout : sans cela, une ligne plus mince qu'un
    // point tomberait entre deux centres et n'eclairerait rien.
    let g = floor(b.xy);
    let d = ceil(b.zw);
    let droite = v == 1u || v == 3u || v == 4u;
    let bas = v == 2u || v == 4u || v == 5u;
    let p = vec2<f32>(select(g.x, d.x, droite), select(g.y, d.y, bas));
    var s: Sortie;
    s.position = vec4<f32>(p.x / r.image.x * 2.0 - 1.0, 1.0 - p.y / r.image.y * 2.0, 0.0, 1.0);
    s.boite = b;
    s.lumiere = e.lumiere.rgb;
    return s;
}

@fragment
fn fs(e: Sortie) -> @location(0) vec4<f32> {
    let p = e.position.xy;
    let c = clamp(
        min(e.boite.zw, p + vec2<f32>(0.5)) - max(e.boite.xy, p - vec2<f32>(0.5)),
        vec2<f32>(0.0),
        vec2<f32>(1.0),
    );
    return vec4<f32>(e.lumiere * (c.x * c.y), 1.0);
}

//// FLOU : une gaussienne dans un sens. Lue dans une image deux fois plus fine, elle la reduit au passage.
struct Flou {
    // Le pas, d'un point de l'image ecrite, en part de l'image lue ; l'ecart-type, en points.
    pas: vec2<f32>,
    sigma: f32,
    _r: f32,
};
@group(0) @binding(0) var<uniform> f: Flou;
@group(0) @binding(1) var lisse: sampler;
@group(0) @binding(2) var source: texture_2d<f32>;

struct Coin {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) v: u32) -> Coin {
    let uv = vec2<f32>(f32((v << 1u) & 2u), f32(v & 2u));
    var s: Coin;
    s.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    s.uv = uv;
    return s;
}

@fragment
fn fs(e: Coin) -> @location(0) vec4<f32> {
    var somme = textureSampleLevel(source, lisse, e.uv, 0.0).rgb;
    var poids = 1.0;
    // Au-dela de trois ecarts-types et un tiers, il reste moins d'un millieme de la lumiere.
    let bout = ceil(f.sigma * 3.3);
    // La borne est ecrite : un ecart-type faux ne fige pas la carte.
    for (var i = 1u; i < 64u; i = i + 1u) {
        let x = f32(i);
        if x > bout {
            break;
        }
        let g = exp(-x * x / (2.0 * f.sigma * f.sigma));
        let d = f.pas * x;
        somme += g * textureSampleLevel(source, lisse, e.uv + d, 0.0).rgb;
        somme += g * textureSampleLevel(source, lisse, e.uv - d, 0.0).rgb;
        poids += 2.0 * g;
    }
    return vec4<f32>(somme / poids, 1.0);
}

//// MELE : les trois lueurs s'additionnent en lumiere vraie, puis passent a l'ecran ; encore dans la petite image.
struct Reglage {
    ecran: vec4<f32>,
    image: vec4<f32>,
    parts: vec4<f32>,
};
@group(0) @binding(0) var<uniform> r: Reglage;
@group(0) @binding(1) var lisse: sampler;
@group(0) @binding(2) var pres: texture_2d<f32>;
@group(0) @binding(3) var moyen: texture_2d<f32>;
@group(0) @binding(4) var loin: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((v << 1u) & 2u), f32(v & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// La loi de l'ecran (sRGB) : ce qu'il faut lui demander pour qu'il emette cette lumiere-la.
fn a_l_ecran(l: vec3<f32>) -> vec3<f32> {
    let clair = 1.055 * pow(max(l, vec3<f32>(1e-9)), vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return select(clair, l * 12.92, l <= vec3<f32>(0.0031308));
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = position.xy / r.image.xy;
    let somme = r.parts.x * textureSampleLevel(pres, lisse, uv, 0.0).rgb
        + r.parts.y * textureSampleLevel(moyen, lisse, uv, 0.0).rgb
        + r.parts.z * textureSampleLevel(loin, lisse, uv, 0.0).rgb;
    let l = a_l_ecran(vec3<f32>(1.0) - exp(-r.parts.w * somme)) * r.image.z;
    return vec4<f32>(l, max(l.r, max(l.g, l.b)));
}

//// POSE : la petite image, agrandie, la ou elle eclaire : un carreau noir ne se dessine pas.
struct Reglage {
    ecran: vec4<f32>,
    image: vec4<f32>,
    parts: vec4<f32>,
};
@group(0) @binding(0) var<uniform> r: Reglage;
@group(0) @binding(1) var lisse: sampler;
@group(0) @binding(2) var melee: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> @builtin(position) vec4<f32> {
    // Un carreau : quatre points de la petite image de cote. La marge en fait un nombre entier.
    let cote = 4.0 * r.ecran.z;
    let colonnes = u32(ceil(r.ecran.x / cote));
    let coin = vec2<f32>(f32(i % colonnes), f32(i / colonnes));
    let point = coin * 4.0 + vec2<f32>(r.ecran.w / r.ecran.z);
    // Quatre lectures, chacune au milieu de quatre points : la moyenne des seize, exacte.
    var clarte = 0.0;
    for (var k = 0u; k < 4u; k++) {
        let la = point + vec2<f32>(1.0 + 2.0 * f32(k & 1u), 1.0 + 2.0 * f32(k >> 1u));
        clarte += textureSampleLevel(melee, lisse, la / r.image.xy, 0.0).a * 0.25;
    }
    // Sous un seizieme de demi-niveau en moyenne, aucun des seize n'atteint un demi-niveau.
    if clarte < 0.5 / 255.0 / 16.0 {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let droite = v == 1u || v == 3u || v == 4u;
    let bas = v == 2u || v == 4u || v == 5u;
    let p = (coin + vec2<f32>(select(0.0, 1.0, droite), select(0.0, 1.0, bas))) * cote;
    return vec4<f32>(p.x / r.ecran.x * 2.0 - 1.0, 1.0 - p.y / r.ecran.y * 2.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let p = position.xy;
    let l = textureSampleLevel(melee, lisse, (p + vec2<f32>(r.ecran.w)) / (r.ecran.z * r.image.xy), 0.0);
    // Un grain d'un demi-niveau, seulement la ou il y a de la lumiere : sans lui, un degrade aussi
    // sombre et aussi large se voit en marches.
    let grain = fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715)))) - 0.5;
    return max(l + vec4<f32>(grain / 255.0 * min(1.0, l.a * 255.0)), vec4<f32>(0.0));
}
