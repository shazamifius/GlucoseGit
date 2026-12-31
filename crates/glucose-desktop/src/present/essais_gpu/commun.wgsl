// Une lumiere des essais (fiche 715) : dix-huit quatuors, dans l'ordre de `Lumiere::en_vecteurs`. Les quatre premiers sont a toutes :
// ses bornes, la carte qu'elle entoure, puis (rayon, genre, unite, seconde part du grain), puis le fond du canevas et le depart du grain. Les douze suivants sont a sa loi, les deux derniers a son grain.
struct Lumiere {
    bornes: vec4<f32>,
    carte: vec4<f32>,
    reglage: vec4<f32>,
    fond: vec4<f32>,
    loi: array<vec4<f32>, 12>,
    // Comment chacune des deux echelles tourne et grossit ; puis la premiere part, le saut, la force et sa perte.
    relais: vec4<f32>,
    grain: vec4<f32>,
};

struct Ecran { taille: vec2<f32>, _r: vec2<f32> };

@group(0) @binding(0) var<storage, read> lumieres: array<Lumiere>;
@group(0) @binding(1) var<uniform> ecran: Ecran;
@group(0) @binding(2) var bruit: texture_2d<f32>;
@group(0) @binding(3) var entre_deux: sampler;

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) rang: u32,
};

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Sortie {
    let b = lumieres[i].bornes;
    // Sous sa carte elle vaut zero : l'anneau ne l'y calcule pas.
    var c = creux(lumieres[i].carte, lumieres[i].reglage.x, 0.5, b);
    if lumieres[i].reglage.y > 1.5 {
        // Une trace n'a plus de carte : elle se pose entiere.
        c = vec4<f32>(b.x, b.w, b.z, b.w);
    }
    let e = anneau(v, b, c);
    var s: Sortie;
    s.position = vec4<f32>(e.x / ecran.taille.x * 2.0 - 1.0, 1.0 - e.y / ecran.taille.y * 2.0, 0.0, 1.0);
    s.rang = i;
    return s;
}

@fragment
fn fs(e: Sortie) -> @location(0) vec4<f32> {
    let i = e.rang;
    let p = e.position.xy;
    let carte = lumieres[i].carte;
    let r = lumieres[i].reglage;
    let q = (p - carte.xy) / r.z;
    let cote = (carte.zw - carte.xy) / r.z;
    // Chaque point lit la lumiere un peu a cote : le grain n'invente aucune couleur.
    let g = grain(i, q);
    let la = q + g.xy * lumieres[i].grain.y;
    var couleur: vec4<f32>;
    if r.y > 1.5 {
        couleur = trace(i, la, cote, g.z);
    } else if r.y < 0.5 {
        couleur = fenetre(i, la, cote, 1.0 / r.z, g.z);
    } else {
        couleur = tube(i, la, cote);
    }
    if couleur.a > 0.0 {
        couleur = vec4<f32>(max(couleur.rgb + contre_les_bandes(p), vec3<f32>(0.0)), couleur.a);
    }
    if r.y > 1.5 {
        return couleur;
    }
    return couleur * (1.0 - clamp(0.5 - distance(carte, r.x, p), 0.0, 1.0));
}

// Le grain en ce point du bloc, lu a deux echelles qui se relaient : `grain::Reglage::en`.
fn grain(i: u32, q: vec2<f32>) -> vec3<f32> {
    let a = lumieres[i].relais;
    let depart = lumieres[i].fond.w;
    let la = vec2<f32>(q.x * a.x - q.y * a.y, q.x * a.y + q.y * a.x) + depart;
    let ici = vec2<f32>(q.x * a.z - q.y * a.w, q.x * a.w + q.y * a.z) + depart + 37.0;
    let gros = textureSampleLevel(bruit, entre_deux, la / 512.0, 0.0).rgb;
    let fin = textureSampleLevel(bruit, entre_deux, ici / 512.0, 0.0).rgb;
    return ((gros * 2.0 - 1.0) * lumieres[i].grain.x + (fin * 2.0 - 1.0) * lumieres[i].reglage.w) * 4.0;
}

// La clarte d'un grain, a `reste` de la pleine lumiere.
fn sensible(i: u32, reste: f32, clarte: f32) -> f32 {
    let k = lumieres[i].grain.z * pow(max(reste, 0.0), lumieres[i].grain.w);
    return exp(k * clarte - 0.5 * k * k);
}

// Moins d'un niveau, au hasard, a chaque pixel d'ecran : `grain::contre_les_bandes`, au bit pres.
fn contre_les_bandes(p: vec2<f32>) -> f32 {
    let c = vec2<i32>(floor(p));
    var h = (bitcast<u32>(c.x) * 0x9E3779B1u) ^ (bitcast<u32>(c.y) * 0x85EBCA77u);
    h ^= h >> 15u;
    h *= 0x2C1B3C6Du;
    h ^= h >> 12u;
    h *= 0x297A2D39u;
    h ^= h >> 15u;
    return (f32(h & 0xFFFFu) / 65536.0 - 0.5) / 255.0;
}
