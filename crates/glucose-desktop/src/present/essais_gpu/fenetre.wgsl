// La fenetre allumee : la loi de `renderer/essais/fenetre.rs`, avec les memes nombres.
const DEBORD: f32 = 30.0;
const PORTEE: f32 = 300.0;
const HAUTEUR: f32 = 26.0;
const CHAUD: vec3<f32> = vec3<f32>(0.42, 1.05, 2.6);
const FROID: vec3<f32> = vec3<f32>(1.75, 0.80, 0.62);
const PRISME: vec2<f32> = vec2<f32>(-5.945, 5.353);
const DEUX_PI: f32 = 6.2831853;

// Ce que la source envoie de ce point.
fn source(q: vec2<f32>, cote: vec2<f32>) -> vec3<f32> {
    let foyer = vec2<f32>(-0.25 * DEBORD, 0.75 * cote.y);
    let au_loin = max(q.x - foyer.x, 0.0) / cote.x;
    let en_haut = max(foyer.y - q.y, 0.0) / cote.y;
    let dehors = length(max(vec2<f32>(foyer.x - q.x, q.y - foyer.y), vec2<f32>(0.0))) / 90.0;
    let chaud = 1.0 / (1.0 + exp(clamp(-(q.y - 0.45 * cote.y) / (0.12 * cote.y), -40.0, 40.0)));
    let verre = mix(FROID, CHAUD, chaud);
    return vec3<f32>(15.0, 13.2, 16.8)
        * exp(-(2.6 * au_loin * verre + 0.64 * en_haut * FROID + 0.35 * dehors * CHAUD));
}

// La part d'un disque qui depasse chacun des quatre bords.
fn disque(d: vec4<f32>, rayon: f32) -> vec4<f32> {
    let u = clamp(d / rayon, vec4<f32>(-1.0), vec4<f32>(1.0));
    return 0.5 + (asin(u) + u * sqrt(1.0 - u * u)) / 3.14159265;
}

fn traine(d: vec4<f32>, large: f32) -> vec4<f32> {
    let bas = 0.5 * exp(-abs(d) / large);
    return select(1.0 - bas, bas, d < vec4<f32>(0.0));
}

// Haut, droite, bas, gauche.
fn part(b: vec4<f32>) -> f32 {
    return max(b.x + b.z - 1.0, 0.0) * max(b.y + b.w - 1.0, 0.0);
}

fn bords(i: u32, q: vec2<f32>) -> vec4<f32> {
    let p = vec3<f32>(q, 1.0);
    return vec4<f32>(
        dot(lumieres[i].loi[0].xyz, p), dot(lumieres[i].loi[1].xyz, p),
        dot(lumieres[i].loi[2].xyz, p), dot(lumieres[i].loi[3].xyz, p),
    );
}

// L'angle sous lequel on voit la source jusqu'a chacune des quatre colonnes, a cette hauteur.
fn angle(px: vec4<f32>, py: f32) -> vec4<f32> {
    return atan(px * py / (HAUTEUR * sqrt(HAUTEUR * HAUTEUR + px * px + py * py)));
}

fn voile(i: u32, q: vec2<f32>) -> vec3<f32> {
    let px = lumieres[i].loi[10] - q.x;
    let r = lumieres[i].loi[11];
    let a = angle(px, r.x - q.y);
    let b = angle(px, r.y - q.y);
    let c = angle(px, r.z - q.y);
    let haut = b - a;
    let bas = c - b;
    let h = haut.yzw - haut.xyz;
    let g = bas.yzw - bas.xyz;
    return (h.x * lumieres[i].loi[4].rgb + g.x * lumieres[i].loi[5].rgb
        + h.y * lumieres[i].loi[6].rgb + g.y * lumieres[i].loi[7].rgb
        + h.z * lumieres[i].loi[8].rgb + g.z * lumieres[i].loi[9].rgb) / DEUX_PI;
}

// Une couleur, arrivee a cote des autres : sa part nette, sans le voile ni le halo.
fn nette(i: u32, q: vec2<f32>, pres: f32, loin: f32, pixel: f32) -> f32 {
    let b = bords(i, q);
    return 0.58 * part(disque(b, max(pres, pixel))) + 0.42 * part(disque(b, max(loin, pixel)));
}

fn lineaire(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn a_l_ecran(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(max(c, vec3<f32>(1e-9)), vec3<f32>(1.0 / 2.4)) - 0.055, 12.92 * c, c <= vec3<f32>(0.0031308));
}

fn fenetre(i: u32, q: vec2<f32>, cote: vec2<f32>, pixel: f32, clarte: f32) -> vec4<f32> {
    let v = voile(i, q);
    let ici = source(q, cote);
    let b = bords(i, q);
    let rouge = q - PRISME;
    let bleu = q + PRISME * 0.9;
    var recue = vec3<f32>(0.15, 0.12, 0.12) * v;
    recue.r += 0.58 * nette(i, rouge, 6.72, 29.1, pixel) * source(rouge, cote).r
        + 0.27 * part(traine(b, max(24.0, pixel))) * ici.r;
    recue.g += 0.53 * nette(i, q, 6.0, 26.0, pixel) * ici.g
        + 0.35 * part(traine(b, max(12.0, pixel))) * ici.g;
    recue.b += 0.78 * nette(i, bleu, 5.4, 23.4, pixel) * source(bleu, cote).b
        + 0.10 * part(traine(b, max(17.0, pixel))) * ici.b;
    if lumieres[i].loi[3].w > 0.5 {
        // Une seule couleur : la meme lumiere, sans le prisme.
        let teinte = vec3<f32>(lumieres[i].loi[0].w, lumieres[i].loi[1].w, lumieres[i].loi[2].w);
        recue = (recue.r + recue.g + recue.b) / 3.0 * teinte;
    }
    let hors = length(max(max(-q, q - cote), vec2<f32>(0.0))) / PORTEE;
    let borne = max(1.0 - hors * hors, 0.0);
    recue *= borne * borne;

    let pleine = 1.0 - exp(-recue);
    let reste = 1.0 - (pleine.r + pleine.g + pleine.b) / 3.0;
    let prise = 1.0 - exp(-recue * sensible(i, reste, clarte));
    let fond = lumieres[i].fond.rgb;
    let noir = lineaire(fond);
    let blanc = lineaire(vec3<f32>(lumieres[i].loi[4].w, lumieres[i].loi[5].w, lumieres[i].loi[6].w));
    let vue = a_l_ecran(noir + (blanc - noir) * pow(max(prise, vec3<f32>(0.0)), vec3<f32>(1.12)));
    // La moindre opacite qui rende exactement `vue` sur le fond.
    let il_faut = max((vue - fond) / max(1.0 - fond, vec3<f32>(1e-3)), (fond - vue) / max(fond, vec3<f32>(1e-3)));
    let alpha = clamp(max(max(il_faut.r, il_faut.g), il_faut.b), 0.0, 1.0);
    return vec4<f32>(clamp(vue - fond * (1.0 - alpha), vec3<f32>(0.0), vec3<f32>(alpha)), alpha);
}
