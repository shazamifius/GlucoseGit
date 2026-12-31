//! **Les lueurs sur la carte** : une ombre de boîte est un produit de deux profils, donc un
//! nuanceur de six lignes.
//!
//! # Pourquoi cette passe existe, et pourquoi elle est la première après les photos
//!
//! Sur la session de terrain du 21/09, une fois les photos passées sur la carte, `halos` est
//! le **premier poste réel** de tous les gestes dont l'utilisateur se plaint :
//!
//! ```text
//!     repos               4,10 ms   (premier)
//!     deplacer la vue     4,10 ms   (premier apres l'attente du tempo)
//!     glisser un noeud    5,00 ms   (premier)
//!     selectionner        4,63 ms   (premier)
//! ```
//!
//! La cause est géométrique, et [`crate::renderer::halo`] la nomme : une ombre déborde de sa
//! carte de la portée du flou, donc elle touche bien plus de pixels qu'elle n'en désigne —
//! 109 000 pour une carte de 240 × 60. Vingt cartes, et la passe couvre l'écran plusieurs
//! fois. Seize fils l'ont fait tomber de 8,86 à 4,43 ms, et c'est là que le processeur
//! s'arrête : le découpage est horizontal, et des cartes alignées verticalement n'occupent
//! que trois bandes sur seize.
//!
//! # Ce que la carte fait de mieux, et ce n'est pas « aller plus vite »
//!
//! Le remplissage est **exactement** ce pour quoi une carte est faite : des lots homogènes,
//! sans branche, sans dépendance entre pixels. La fiche 21 le dit dans ces termes, et c'est
//! la raison de cette passe — pas un repli parce que le processeur échouerait.
//!
//! Le processeur, lui, garde ce qu'il fait de mieux et que la carte ne saurait pas faire : le
//! **culling**, le calcul de la teinte symbiotique (qui dépend du voisinage), et la décision
//! de ce qui se dessine. C'est le socle de la fiche 21, et rien n'en descend ici.
//!
//! # LUEUR-GPU-1 — le nuanceur est la formule, pas une approximation de la formule
//!
//! [`crate::renderer::halo`] établit qu'une ombre de boîte floutée par une gaussienne est
//! **séparable**, et que c'est exact :
//!
//! ```text
//!     α(x, y) = A · P(x ; gauche, droite) · P(y ; haut, bas)
//!     P(t ; a, b) = Φ(t − a) − Φ(t − b)
//! ```
//!
//! Le processeur échantillonne `Φ` dans une table, parce qu'un masque pré-calculé doit être
//! discret. La carte n'a pas cette contrainte : elle évalue `Φ` **analytiquement**, par
//! `Φ(t) = ½(1 + erf(t / σ√2))`, avec l'approximation d'Abramowitz & Stegun 7.1.26 dont
//! l'erreur maximale vaut 1,5·10⁻⁷ — soit **un millième du demi-niveau** de huit bits.
//!
//! Ce n'est donc pas une voie qui abîme pour aller vite : c'est la même loi, écrite pour un
//! matériel qui sait l'évaluer par million. L'écart mesuré entre les deux voies est celui de
//! la table discrète du processeur, et un test le borne.

/// Les tuiles du monde que posent les lueurs : leurs bords en unités locales à l'origine de la
/// tuile (fiche 301).
pub type Monde = super::monde_gpu::Monde<Lueur>;

use super::monde_gpu::{Reserve, Table};
use crate::renderer::essais::lampe::Lampe;

/// Où une lueur se pose, et de quelle couleur.
///
/// Les longueurs sont en **pixels d'écran**, comme la [`crate::renderer::halo::HaloBox`] dont
/// elle vient : c'est le socle qui a déjà mis la vue à l'échelle et fait le culling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lueur {
    /// La boîte **dilatée** de la carte — celle que le flou étale.
    pub gauche: f32,
    pub haut: f32,
    pub droite: f32,
    pub bas: f32,
    /// L'écart-type de la gaussienne, en pixels d'écran.
    pub sigma: f32,
    /// L'opacité au plateau, de 0 à 1.
    pub alpha: f32,
    /// La distance au-delà de laquelle la lueur ne peut plus changer un pixel (HALO-2).
    pub portee: f32,
    /// La teinte symbiotique, de 0 à 1 par canal.
    pub rouge: f32,
    pub vert: f32,
    pub bleu: f32,
    /// La carte qui découpe la lueur (LUEUR-1) : ses bords et son rayon. Une boîte vide —
    /// gauche au-delà de droite — ne découpe rien : sa distance est positive partout.
    pub carte: [f32; 4],
    pub rayon: f32,
}

/// Ce qu'une lueur occupe dans le tampon : quatre `vec4`, l'alignement d'un élément de tableau.
const OCTETS_LUEUR: usize = 64;

/// La boîte qui ne découpe rien.
const SANS_CARTE: [f32; 4] = [0.0, 0.0, -1.0, -1.0];

impl Lueur {
    /// **La lueur que le socle a décrite**, traduite pour la carte : même boîte, même flou,
    /// même découpe.
    pub(crate) fn de(
        boite: crate::renderer::halo::HaloBox,
        (r, v, b): (u8, u8, u8),
        alpha: u8,
    ) -> Self {
        let (carte, rayon) = boite.carte.map_or((SANS_CARTE, 0.0), |c| {
            ([c.gauche, c.haut, c.droite, c.bas], c.rayon)
        });
        Self {
            gauche: boite.left,
            haut: boite.top,
            droite: boite.right,
            bas: boite.bottom,
            sigma: boite.sigma,
            alpha: f32::from(alpha) / 255.0,
            portee: crate::renderer::halo::portee_du_flou(boite.sigma, alpha),
            rouge: f32::from(r) / 255.0,
            vert: f32::from(v) / 255.0,
            bleu: f32::from(b) / 255.0,
            carte,
            rayon,
        }
    }

    /// Écrit la lueur ; `tuile` est le rang de sa tuile, plus un (0 : elle est déjà à l'écran).
    fn ecrire(&self, dans: &mut Vec<u8>, tuile: u32) {
        for v in [
            self.gauche,
            self.haut,
            self.droite,
            self.bas,
            self.sigma,
            self.alpha,
            self.portee,
            self.rayon,
            self.rouge,
            self.vert,
            self.bleu,
            tuile as f32,
            self.carte[0],
            self.carte[1],
            self.carte[2],
            self.carte[3],
        ] {
            dans.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// La loi des rectangles arrondis, puis la lueur.
const NUANCEUR: &str = concat!(
    include_str!("arrondi.wgsl"),
    include_str!("lampe.wgsl"),
    r#"
struct Lueur {
    // gauche, haut, droite, bas de la boite dilatee, en pixels d'ecran.
    boite: vec4<f32>,
    // sigma, alpha, portee, et le rayon des coins de la carte.
    reglage: vec4<f32>,
    // La teinte symbiotique, et une reserve : un element s'aligne sur seize octets.
    couleur: vec4<f32>,
    // La carte qui decoupe la lueur : gauche, haut, droite, bas (LUEUR-1).
    carte: vec4<f32>,
};

// La taille de l'ecran, la part que la lumiere de loin a prise a chaque lueur (fiche 675), et la fenetre allumee (fiche 723).
struct Ecran { taille: vec2<f32>, eteinte: f32, portee: f32, lampe: vec4<f32> };

@group(0) @binding(0) var<storage, read> lueurs: array<Lueur>;
@group(0) @binding(1) var<uniform> ecran: Ecran;
// Le monde dans un tampon qui dure (fiche 301) : pour chaque tuile, (echelle, dx, dy).
@group(0) @binding(2) var<storage, read> tuiles: array<vec4<f32>>;

// **La lueur, a l'ecran.** Une lueur du monde (`couleur.w` > 0 : le rang de sa tuile, plus un) est
// en unites locales a l'origine de sa tuile : ses bords, son flou, sa carte et son rayon passent a
// l'ecran par l'echelle et le decalage de la tuile. Sa portee — la marge du quad — est celle d'un
// flou continu, a un demi-pixel pres : le quad n'est qu'une borne, la loi est analytique.
fn a_l_ecran(l0: Lueur) -> Lueur {
    var l = l0;
    let rang = u32(l.couleur.w);
    if rang != 0u {
        let t = tuiles[rang - 1u];
        let d = vec4<f32>(t.yz, t.yz);
        l.boite = l.boite * t.x + d;
        l.carte = l.carte * t.x + d;
        l.reglage = vec4<f32>(l.reglage.x * t.x, l.reglage.y, l.reglage.z * t.x + 2.0, l.reglage.w * t.x);
    }
    return l;
}

struct Sortie {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) rang: u32,
    @location(1) @interpolate(flat) reste: f32,
};

// Le quad d'une lueur : sa boite dilatee, etendue de la PORTEE du flou de chaque cote.
// Au-dela, la lueur ne peut plus changer un pixel -- c'est HALO-2, et le socle l'a mesure.
// L'ordre de dessin du monde (fiche 305) : la lueur que chaque instance pose, rangée par le rang
// du nœud dans le tableau. Les lueurs de l'écran ne le lisent pas.
@group(0) @binding(3) var<storage, read> ordre: array<u32>;

@vertex
fn vs(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Sortie {
    return sommet(v, i);
}

@vertex
fn vs_monde(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Sortie {
    return sommet(v, ordre[i]);
}

fn sommet(v: u32, i: u32) -> Sortie {
    let l = a_l_ecran(lueurs[i]);
    let p = l.reglage.z;
    // Sous sa carte, la lueur vaut zero (LUEUR-1) : l'anneau ne l'y calcule pas. Sans carte, la
    // boite vide n'a pas de creux.
    let b = vec4<f32>(l.boite.xy - vec2<f32>(p), l.boite.zw + vec2<f32>(p));
    let e = anneau(v, b, creux(l.carte, l.reglage.w, 0.5, b));
    var s: Sortie;
    s.position = vec4<f32>(
        e.x / ecran.taille.x * 2.0 - 1.0,
        1.0 - e.y / ecran.taille.y * 2.0,
        0.0,
        1.0,
    );
    s.rang = i;
    s.reste = (1.0 - ecran.eteinte) * laisse(ecran.lampe, ecran.portee, l.carte);
    return s;
}

// erf par Abramowitz & Stegun 7.1.26 : erreur maximale 1,5e-7, soit un milliieme du
// demi-niveau de huit bits. Ce n'est donc pas une approximation VISIBLE, c'est la formule.
fn erf(x: f32) -> f32 {
    let a = abs(x);
    let t = 1.0 / (1.0 + 0.3275911 * a);
    let poly = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741
        + t * (-1.453152027 + t * 1.061405429))));
    return sign(x) * (1.0 - poly * exp(-a * a));
}

// La gaussienne cumulee : la fraction de la lueur qui tombe a gauche de la distance `t`.
fn phi(t: f32, inv: f32) -> f32 {
    return 0.5 * (1.0 + erf(t * inv));
}

@fragment
fn fs(e: Sortie) -> @location(0) vec4<f32> {
    let l = a_l_ecran(lueurs[e.rang]);
    // 1 / (sigma * racine de deux). Le plancher evite la division par zero d'une carte
    // vue de tres loin ; a cette valeur, phi est deja la marche d'un bord net, ce qui est
    // exactement ce que le processeur produit avec un noyau d'un seul echantillon.
    let inv = 1.0 / (max(l.reglage.x, 1e-4) * 1.41421356);
    let p = e.position.xy;
    let px = phi(p.x - l.boite.x, inv) - phi(p.x - l.boite.z, inv);
    let py = phi(p.y - l.boite.y, inv) - phi(p.y - l.boite.w, inv);
    // LUEUR-1 : l'ombre CSS est decoupee a l'interieur de sa boite -- la couverture de la
    // carte, `couverture_d_un_plein` du noyau, la retire.
    let dedans = clamp(0.5 - distance(l.carte, l.reglage.w, p), 0.0, 1.0);
    let a = l.reglage.y * px * py * (1.0 - dedans) * e.reste;
    // Premultiplie : la meme loi que `blend_pixel` du processeur, qui ecrit
    // `(c x a + d x (255 - a)) / 255` par canal.
    return vec4<f32>(l.couleur.rgb * a, a);
}
"#
);

/// La passe des lueurs : un quad par carte, un nuanceur, aucun tampon de sommets.
pub struct Lueurs {
    pipeline: wgpu::RenderPipeline,
    /// Le même nuanceur, dans l'ordre du tableau : ce que pose le monde (fiche 305).
    pipeline_monde: wgpu::RenderPipeline,
    disposition: wgpu::BindGroupLayout,
    liaison: wgpu::BindGroup,
    tampon: wgpu::Buffer,
    ecran: wgpu::Buffer,
    /// Combien de lueurs le tampon peut porter avant d'être refait.
    capacite: usize,
    /// Combien [`Lueurs::preparer`] en a retenues pour cette image.
    posees: usize,
    /// La part de chaque lueur que la lumière de loin a prise, de 0 à 1 (fiche 675).
    eteinte: f32,
    /// La fenêtre allumée, qui éteint la lueur de son bloc et baisse les autres (fiche 723).
    lampe: Option<Lampe>,
    /// **Le monde dans un tampon qui dure** (fiche 301) : les lueurs des tuiles, écrites une
    /// fois, et la table qui les porte à l'écran.
    reserve: Reserve,
    table: Table,
    liaison_monde: Option<wgpu::BindGroup>,
}

/// Combien de lueurs le tampon porte au départ — il grandit si l'écran en demande plus.
const LUEURS_AU_DEPART: usize = 256;

impl Lueurs {
    pub fn nouvelles(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let disposition = Self::disposition(peripherique);
        let pipeline = Self::pipeline(peripherique, format, &disposition, (NUANCEUR, "vs"));
        let pipeline_monde =
            Self::pipeline(peripherique, format, &disposition, (NUANCEUR, "vs_monde"));
        let tampon = Self::tampon(peripherique, LUEURS_AU_DEPART);
        let ecran = peripherique.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lueurs: ecran"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let table = Table::nouvelle(peripherique, "lueurs: tuiles");
        let liaison = Self::liaison(
            peripherique,
            &disposition,
            &tampon,
            (&ecran, &table, &table.tampon.tampon),
        );
        Self {
            pipeline,
            pipeline_monde,
            disposition,
            liaison,
            tampon,
            ecran,
            reserve: Reserve::nouvelle(peripherique, "lueurs: monde", OCTETS_LUEUR as u64),
            table,
            liaison_monde: None,
            capacite: LUEURS_AU_DEPART,
            posees: 0,
            eteinte: 0.0,
            lampe: None,
        }
    }

    fn disposition(peripherique: &wgpu::Device) -> wgpu::BindGroupLayout {
        peripherique.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lueurs"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        })
    }

    fn pipeline(
        peripherique: &wgpu::Device,
        format: wgpu::TextureFormat,
        disposition: &wgpu::BindGroupLayout,
        (nuanceur, entree): (&str, &str),
    ) -> wgpu::RenderPipeline {
        let module = peripherique.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lueurs"),
            source: wgpu::ShaderSource::Wgsl(nuanceur.into()),
        });
        let agencement = peripherique.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lueurs"),
            bind_group_layouts: &[Some(disposition)],
            immediate_size: 0,
        });
        peripherique.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lueurs"),
            layout: Some(&agencement),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some(entree),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // Source-over en premultiplie : deux lueurs qui se chevauchent se
                    // composent dans l'ordre des instances, comme le processeur les peint
                    // l'une apres l'autre.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        })
    }

    fn tampon(peripherique: &wgpu::Device, combien: usize) -> wgpu::Buffer {
        peripherique.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lueurs: poses"),
            size: (combien.max(1) * OCTETS_LUEUR) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn liaison(
        peripherique: &wgpu::Device,
        disposition: &wgpu::BindGroupLayout,
        tampon: &wgpu::Buffer,
        (ecran, table, ordre): (&wgpu::Buffer, &Table, &wgpu::Buffer),
    ) -> wgpu::BindGroup {
        peripherique.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lueurs"),
            layout: disposition,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: tampon.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: ecran.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: table.tampon.tampon.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: ordre.as_entire_binding(),
                },
            ],
        })
    }

    /// **Laisse la place à la lumière de loin** (fiche 675), à la part qu'elle a prise : à 1, plus une lueur ne se dessine. À appeler
    /// avant de les préparer.
    pub fn eteindre(&mut self, part: f32) {
        self.eteinte = part;
    }

    /// **La fenêtre allumée de cette image**, s'il y en a une. À appeler avant de les préparer.
    pub(crate) fn sous_la_lampe(&mut self, lampe: Option<Lampe>) {
        self.lampe = lampe;
    }

    fn ecrire_l_ecran(&self, file: &wgpu::Queue, ecran: (f32, f32)) {
        let lampe = self.lampe.unwrap_or(Lampe {
            carte: [0.0; 4],
            portee: 0.0,
        });
        let [g, h, d, b] = lampe.carte;
        let cadre: Vec<u8> = [
            ecran.0,
            ecran.1,
            self.eteinte,
            lampe.portee,
            g,
            h,
            d,
            b,
        ]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
        file.write_buffer(&self.ecran, 0, &cadre);
    }

    /// **Écrit les lueurs dans le tampon.** À appeler avant d'ouvrir la passe : un tampon ne
    /// s'écrit pas pendant qu'on dessine.
    pub fn preparer(
        &mut self,
        peripherique: &wgpu::Device,
        file: &wgpu::Queue,
        ecran: (f32, f32),
        lueurs: &[Lueur],
    ) {
        self.posees = lueurs.len();
        if lueurs.is_empty() {
            return;
        }
        if lueurs.len() > self.capacite {
            // Le tampon suit ce que l'ecran demande : il grandit par doublements, donc il
            // cesse de grandir en quelques images. Aucun nombre n'a eu a etre choisi.
            self.capacite = lueurs.len().next_power_of_two();
            self.tampon = Self::tampon(peripherique, self.capacite);
            self.liaison = Self::liaison(
                peripherique,
                &self.disposition,
                &self.tampon,
                (&self.ecran, &self.table, &self.table.tampon.tampon),
            );
        }
        let mut octets = Vec::with_capacity(lueurs.len() * OCTETS_LUEUR);
        for lueur in lueurs {
            lueur.ecrire(&mut octets, 0);
        }
        file.write_buffer(&self.tampon, 0, &octets);
        self.ecrire_l_ecran(file, ecran);
    }

    /// **Écrit le monde de cette image** (fiche 301) : les lueurs que la carte ne connaît pas, et la
    /// table des tuiles. À appeler après [`Lueurs::preparer`], avant d'ouvrir la passe.
    pub fn preparer_le_monde(
        &mut self,
        cible: (&wgpu::Device, &wgpu::Queue),
        ecran: (f32, f32),
        monde: &Monde,
    ) {
        let (peripherique, file) = cible;
        let refait = self.reserve.preparer(
            cible,
            &monde.visibles(),
            |i, dans| {
                let t = &monde.tuiles[i];
                for lueur in t.elements.iter() {
                    lueur.ecrire(dans, t.rang + 1);
                }
                t.elements.len() as u32
            },
            |i| monde.tuiles[i].cles.to_vec(),
        );
        let table = self.table.ecrire(cible, monde.vue, monde.origines());
        if table {
            // La liaison de l'écran lit aussi la table.
            self.liaison = Self::liaison(
                peripherique,
                &self.disposition,
                &self.tampon,
                (&self.ecran, &self.table, &self.table.tampon.tampon),
            );
        }
        if refait || table || self.liaison_monde.is_none() {
            self.liaison_monde = Some(Self::liaison(
                peripherique,
                &self.disposition,
                &self.reserve.tampon.tampon,
                (&self.ecran, &self.table, &self.reserve.ordre.tampon),
            ));
        }
        self.ecrire_l_ecran(file, ecran);
    }

    /// **Pose le monde** dans la passe en cours : une plage de lueurs par tuile visible.
    pub fn poser_le_monde(&self, passe: &mut wgpu::RenderPass<'_>) {
        let Some(liaison) = self.liaison_monde.as_ref() else {
            return;
        };
        let n = self.reserve.a_dessiner();
        if n == 0 || self.eteinte >= 1.0 {
            return;
        }
        passe.set_pipeline(&self.pipeline_monde);
        passe.set_bind_group(0, liaison, &[]);
        passe.draw(0..24, 0..n);
    }

    /// **Pose dans la passe en cours** les lueurs que [`Lueurs::preparer`] a reçues.
    pub fn poser(&self, passe: &mut wgpu::RenderPass<'_>) {
        let Ok(combien) = u32::try_from(self.posees) else {
            return;
        };
        if combien == 0 || self.eteinte >= 1.0 {
            return;
        }
        passe.set_pipeline(&self.pipeline);
        passe.set_bind_group(0, &self.liaison, &[]);
        passe.draw(0..24, 0..combien);
    }
}

#[cfg(test)]
mod creux_tests;
#[cfg(test)]
mod tests;
