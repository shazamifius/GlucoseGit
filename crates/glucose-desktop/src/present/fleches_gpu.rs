//! **Les flèches sur la carte** : la loi du noyau, évaluée en chaque pixel (FLECHE-2).
//!
//! # Pourquoi cette passe existe
//!
//! Peinte au processeur dans la couche du dessus, une flèche coûte deux fois : le temps de la
//! peindre, et les lignes qu'elle touche — une diagonale en touche beaucoup pour peu de
//! pixels, et chacune part sur le bus (BANDE-1). Ici, elle ne coûte que les pixels qu'elle
//! couvre, et la couche du dessus ne porte plus que ses étiquettes, badges et poignées.
//!
//! # Le nuanceur est la loi
//!
//! [`glucose_core::arrow::champ`] écrit une flèche comme un champ : la distance au tracé, la
//! place le long du dégradé, et la composition du halo, du trait et des disques. Le nuanceur
//! recopie ces fonctions ligne pour ligne, en `f32` comme le noyau, dans le même ordre ; ce
//! qui sépare les deux voies est l'arrondi de l'écriture, et l'épreuve le borne.
//!
//! # Un pixel, un seul quad
//!
//! Une flèche est un quad par segment — le segment allongé et épaissi de sa portée — et un
//! par disque. Aux coudes, deux quads se recouvrent : chacun mesure alors la distance à
//! ses **voisins**, et seul celui du plus proche écrit. Un disque n'écrit que ce qu'aucun
//! segment ne possède. Chaque pixel reçoit donc la loi une fois, comme au processeur.
//!
//! # Les voisins suffisent, exactement (fiche 653)
//!
//! Un segment ne possède que des points à moins d'une portée `r` de lui. Si un autre y est plus
//! proche, ce point est aussi à moins de `r` de l'autre : les deux boîtes, élargies de `r`, se
//! touchent. Les segments dont les boîtes ne se touchent pas ne changent donc aucun pixel, et ne
//! se lisent pas : une courbe de quatre-vingts segments se relisait quatre-vingts fois par point.

use glucose_core::arrow::champ::{Champ, Disque};

/// Ce qu'une flèche occupe dans son tampon : douze `vec4`.
const OCTETS_FLECHE: usize = 12 * 16;
/// Un segment : un `vec4`.
const OCTETS_SEGMENT: usize = 16;
/// Une instance : quatre `u32`.
const OCTETS_INSTANCE: usize = 16;

const NUANCEUR: &str = include_str!("fleches_gpu/fleches.wgsl");

/// Ce que [`FlechesGpu::preparer`] écrit : les flèches, leurs segments, et un quad par segment
/// et par disque.
#[derive(Default)]
struct Ecrit {
    fleches: Vec<u8>,
    segments: Vec<u8>,
    instances: Vec<u8>,
}

impl Ecrit {
    fn de(champs: &[Champ]) -> Self {
        let mut e = Self {
            fleches: Vec::with_capacity(champs.len() * OCTETS_FLECHE),
            ..Self::default()
        };
        for (rang, champ) in champs.iter().enumerate() {
            e.fleche(champ);
            let r = champ.portee();
            let boites: Vec<[f32; 4]> = champ.segments.iter().map(|s| boite(*s, r)).collect();
            for (k, b) in boites.iter().enumerate() {
                e.quad(rang, champ, &voisins(&boites, *b), |v| {
                    v.iter().position(|j| *j == k).unwrap_or(0)
                });
            }
            for (j, d) in champ.disques.iter().enumerate() {
                if let Some(d) = d {
                    let c = [d.centre[0], d.centre[1], d.centre[0], d.centre[1]];
                    e.quad(rang, champ, &voisins(&boites, boite(c, d.portee())), |v| {
                        v.len() + j
                    });
                }
            }
        }
        e
    }

    /// Écrit un quad et ses voisins ; `morceau` dit son rang parmi eux.
    fn quad(
        &mut self,
        fleche: usize,
        champ: &Champ,
        voisins: &[usize],
        morceau: impl Fn(&[usize]) -> usize,
    ) {
        let premier = self.segments.len() / OCTETS_SEGMENT;
        for v in voisins.iter().flat_map(|j| champ.segments[*j]) {
            self.segments.extend_from_slice(&v.to_le_bytes());
        }
        for v in [fleche, morceau(voisins), premier, voisins.len()] {
            self.instances.extend_from_slice(&(v as u32).to_le_bytes());
        }
    }

    /// Écrit une flèche dans l'ordre des champs du nuanceur.
    fn fleche(&mut self, c: &Champ) {
        let mut f = |v: f32| self.fleches.extend_from_slice(&v.to_le_bytes());
        c.axe.into_iter().for_each(&mut f);
        for t in c.teintes {
            [t[0], t[1], t[2], 0.0].into_iter().for_each(&mut f);
        }
        [c.halo[0], c.halo[1], c.ame[0], c.ame[1]]
            .into_iter()
            .for_each(&mut f);
        let blanche = if c.ame_blanche { 1.0 } else { 0.0 };
        [blanche, c.portee(), c.opacite, 0.0]
            .into_iter()
            .for_each(&mut f);
        for d in c.disques {
            let present = if d.is_some() { 1.0 } else { 0.0 };
            let d = d.unwrap_or(Disque::default());
            let mut f = |v: f32| self.fleches.extend_from_slice(&v.to_le_bytes());
            [d.centre[0], d.centre[1], d.rayon, d.demi_contour]
                .into_iter()
                .for_each(&mut f);
            [d.fond[0], d.fond[1], d.fond[2], present]
                .into_iter()
                .for_each(&mut f);
            [d.contour[0], d.contour[1], d.contour[2], d.portee()]
                .into_iter()
                .for_each(&mut f);
        }
    }
}

/// La boîte d'un segment, élargie de `r` : tout point à moins de `r` de lui y est.
fn boite(s: [f32; 4], r: f32) -> [f32; 4] {
    [
        s[0].min(s[2]) - r,
        s[1].min(s[3]) - r,
        s[0].max(s[2]) + r,
        s[1].max(s[3]) + r,
    ]
}

/// **Les segments qui peuvent être à portée d'un point de `b`**, dans l'ordre du tracé — c'est lui
/// qui départage deux segments à égale distance.
fn voisins(boites: &[[f32; 4]], b: [f32; 4]) -> Vec<usize> {
    let touche = |a: &[f32; 4]| a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3];
    (0..boites.len()).filter(|j| touche(&boites[*j])).collect()
}

/// Les tampons de la passe, à leur capacité, et le groupe qui les lie au nuanceur.
struct Tampons {
    fleches: wgpu::Buffer,
    segments: wgpu::Buffer,
    instances: wgpu::Buffer,
    /// Combien d'octets chacun peut porter avant d'être refait.
    capacites: [usize; 3],
    liaison: wgpu::BindGroup,
}

/// La passe des flèches : un quad par segment et par disque, un nuanceur.
pub struct FlechesGpu {
    pipeline: wgpu::RenderPipeline,
    disposition: wgpu::BindGroupLayout,
    ecran: wgpu::Buffer,
    tampons: Tampons,
    /// Combien de quads [`FlechesGpu::preparer`] a retenus pour cette image.
    quads: u32,
}

/// Ce que les tampons portent au départ, en octets — ils grandissent si l'écran en demande
/// plus, par doublements.
const OCTETS_AU_DEPART: usize = 16 * 1024;

impl FlechesGpu {
    pub fn nouvelles(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let disposition = disposition(peripherique);
        let ecran = peripherique.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fleches: ecran"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let tampons = Tampons::nouveaux(peripherique, &disposition, &ecran, [OCTETS_AU_DEPART; 3]);
        Self {
            pipeline: pipeline(peripherique, format, &disposition),
            disposition,
            ecran,
            tampons,
            quads: 0,
        }
    }

    /// **Écrit les flèches dans les tampons.** À appeler avant d'ouvrir la passe.
    pub fn preparer(
        &mut self,
        peripherique: &wgpu::Device,
        file: &wgpu::Queue,
        ecran: (f32, f32),
        champs: &[Champ],
    ) {
        let ecrit = Ecrit::de(champs);
        self.quads = (ecrit.instances.len() / OCTETS_INSTANCE) as u32;
        if self.quads == 0 {
            return;
        }
        let voulu = [
            ecrit.fleches.len(),
            ecrit.segments.len(),
            ecrit.instances.len(),
        ];
        if voulu
            .iter()
            .zip(self.tampons.capacites)
            .any(|(v, c)| *v > c)
        {
            let capacites =
                [0, 1, 2].map(|i| voulu[i].next_power_of_two().max(self.tampons.capacites[i]));
            self.tampons =
                Tampons::nouveaux(peripherique, &self.disposition, &self.ecran, capacites);
        }
        file.write_buffer(&self.tampons.fleches, 0, &ecrit.fleches);
        if !ecrit.segments.is_empty() {
            file.write_buffer(&self.tampons.segments, 0, &ecrit.segments);
        }
        file.write_buffer(&self.tampons.instances, 0, &ecrit.instances);
        let mut cadre = Vec::with_capacity(16);
        for v in [ecran.0, ecran.1, 0.0, 0.0] {
            cadre.extend_from_slice(&v.to_le_bytes());
        }
        file.write_buffer(&self.ecran, 0, &cadre);
    }

    /// **Pose dans la passe en cours** les flèches que [`FlechesGpu::preparer`] a reçues.
    pub fn poser(&self, passe: &mut wgpu::RenderPass<'_>) {
        if self.quads == 0 {
            return;
        }
        passe.set_pipeline(&self.pipeline);
        passe.set_bind_group(0, &self.tampons.liaison, &[]);
        passe.draw(0..6, 0..self.quads);
    }
}

impl Tampons {
    fn nouveaux(
        peripherique: &wgpu::Device,
        disposition: &wgpu::BindGroupLayout,
        ecran: &wgpu::Buffer,
        capacites: [usize; 3],
    ) -> Self {
        let tampon = |nom, octets: usize| {
            peripherique.create_buffer(&wgpu::BufferDescriptor {
                label: Some(nom),
                size: octets.max(16) as u64,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let fleches = tampon("fleches: fleches", capacites[0]);
        let segments = tampon("fleches: segments", capacites[1]);
        let instances = tampon("fleches: instances", capacites[2]);
        let liaison = peripherique.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fleches"),
            layout: disposition,
            entries: &[
                entree(0, &fleches),
                entree(1, &segments),
                entree(2, &instances),
                entree(3, ecran),
            ],
        });
        Self {
            fleches,
            segments,
            instances,
            capacites,
            liaison,
        }
    }
}

/// Un tampon lié au nuanceur, à sa place.
fn entree(binding: u32, tampon: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: tampon.as_entire_binding(),
    }
}

fn disposition(peripherique: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entree = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let lecture = wgpu::BufferBindingType::Storage { read_only: true };
    let tous = wgpu::ShaderStages::VERTEX_FRAGMENT;
    peripherique.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("fleches"),
        entries: &[
            entree(0, tous, lecture),
            entree(1, tous, lecture),
            entree(2, wgpu::ShaderStages::VERTEX, lecture),
            entree(
                3,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Uniform,
            ),
        ],
    })
}

fn pipeline(
    peripherique: &wgpu::Device,
    format: wgpu::TextureFormat,
    disposition: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let module = peripherique.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("fleches"),
        source: wgpu::ShaderSource::Wgsl(NUANCEUR.into()),
    });
    let agencement = peripherique.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("fleches"),
        bind_group_layouts: &[Some(disposition)],
        immediate_size: 0,
    });
    peripherique.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fleches"),
        layout: Some(&agencement),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                // Source-over en prémultiplié, dans l'ordre des instances : deux flèches qui se
                // croisent se composent comme le processeur les peint.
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

#[cfg(test)]
mod tests;
