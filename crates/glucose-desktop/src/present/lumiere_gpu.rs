//! **La lumière de loin** (fiche 675) : quand on ne lit plus, chaque texte éclaire autour de lui, et sa couleur dit qui l'a écrit.
//!
//! # Une bande par ligne, et une petite image
//!
//! La lueur la plus fine fait six points d'écart-type : elle cache les lettres. Une ligne éclaire donc comme un rectangle de son
//! encre, celui que GRIS-1 pose déjà de loin ; rien n'est redessiné. Les lignes s'écrivent dans une image à un point sur quatre,
//! qui se floute, se réduit de moitié, se floute encore, deux fois. Les trois se mêlent là, encore en petit. L'écran ne se remplit
//! qu'une fois, à la pose, d'une seule lecture par point, et par carreaux : un carreau noir ne se dessine pas.
//!
//! # LUMIERE-1 : la lumière s'additionne en lumière
//!
//! Les valeurs d'une image ne sont pas de la lumière : `128` en émet un cinquième de `255`. Tout s'additionne et se floute ici en
//! lumière vraie, et ne passe à l'écran qu'à la fin. C'est ce qui garde visible un bloc de deux pixels perdu dans le noir, comme
//! une étoile, sans aucun réglage pour les lointains.
//!
//! # Ce qu'elle coûte
//!
//! Rien quand elle se tait : tant qu'on lit, ou réglage éteint, aucune image n'est même réservée. Sinon, la
//! part de l'écran qui est éclairée — de quatre à sept dixièmes sur son tableau — à une lecture par point, et des petites images qui
//! font ensemble moins d'un dixième d'écran au téléphone, trois dixièmes au poste : elles s'écrivent en points, non en pixels. La lueur d'une boîte s'éteint à mesure, et ne se dessine plus du tout de très loin.
//! Compté, pas mesuré : `examples/bench_lumiere.rs` le dira.

use super::monde_gpu::{Reserve, Table, Tampon};

/// **Ce qui éclaire** : le rectangle d'une ligne, et la lumière qu'elle émet par point couvert.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encre {
    /// Gauche, haut, droite, bas.
    pub boite: [f32; 4],
    /// Rouge, vert, bleu, en lumière vraie : pas les valeurs d'une image.
    pub lumiere: [f32; 3],
}

/// Les lignes des tuiles du monde, en unités locales à l'origine de leur tuile (fiche 301).
pub type Monde = super::monde_gpu::Monde<Encre>;

/// **La lumière de cette image.**
#[derive(Debug, Clone, Default)]
pub struct Lumiere {
    /// Ce qu'elle dit, de 0 (on lit : elle se tait) à 1 (Glucose ne dessine plus de lettres).
    pub parole: f32,
    /// Combien de pixels font un point, sur cet écran.
    pub densite: f32,
    /// Les lignes que les tuiles portent.
    pub monde: Monde,
    /// Celles des textes hors de leur tuile, déjà à l'écran : on les glisse, on les écrit.
    pub encres: Vec<Encre>,
}

/// L'écart-type des trois lueurs, **en points d'écran** à toute échelle : l'une suit la ligne, l'autre le bloc, la dernière joint
/// les voisins.
pub const LARGEURS: [f32; 3] = [6.0, 16.0, 42.0];

/// Le pas de la petite image, en points : la plus fine des lueurs y fait un point et demi, et l'agrandir ne se voit pas.
const PAS: f32 = 4.0;

/// **Jusqu'où une ligne éclaire**, en points : trois écarts-types de la plus large, arrondis au pas de la petite image. Au-delà de
/// l'écran, il faut la connaître d'aussi loin, sinon le bord s'éteint quand on glisse.
pub const PORTEE: f32 = 32.0 * PAS;
const _: () = assert!(PORTEE >= 3.0 * LARGEURS[2] && PORTEE - PAS < 3.0 * LARGEURS[2]);

/// Combien la lumière monte. Le seul nombre réglé à l'œil (`docs/essais/675-lumiere/planche.py`).
const EXPOSITION: f32 = 1.2;

/// La lumière s'additionne : il lui faut plus que huit bits.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

const OCTETS_ENCRE: usize = 32;
const NUANCEURS: &str = include_str!("lumiere.wgsl");

/// Le nuanceur de ce titre.
fn nuanceur(titre: &str) -> String {
    let morceau = NUANCEURS.split("//// ").find(|m| m.starts_with(titre));
    format!("// {}", morceau.unwrap_or_default())
}

/// La taille de chaque petite image, pour cet écran : la première tombe juste, pour que les suivantes en soient la moitié.
fn tailles((largeur, hauteur): (f32, f32), densite: f32) -> [(u32, u32); 3] {
    let cote = |c: f32| {
        let points = (c + 2.0 * PORTEE * densite) / (PAS * densite);
        (points.ceil() as u32).next_multiple_of(4)
    };
    let (l, h) = (cote(largeur), cote(hauteur));
    [(l, h), (l / 2, h / 2), (l / 4, h / 4)]
}

/// **Ce que chaque étage ajoute au flou de celui d'avant**, en points de sa propre image. Deux flous à la suite en font un, dont les
/// carrés s'ajoutent ; et une image réduite floute déjà un peu d'elle-même : une ligne s'y pose par points entiers, chaque
/// réduction en réunit deux, et l'agrandir les fond. Ce qu'elle a déjà étalé se retire.
fn ecarts() -> [f32; 3] {
    let mut etale = PAS * PAS / 12.0;
    std::array::from_fn(|i| {
        let pas = PAS * [1.0, 2.0, 4.0][i];
        if i > 0 {
            etale += pas * pas / 16.0;
        }
        let ajoute = LARGEURS[i] * LARGEURS[i] - pas * pas / 6.0 - etale;
        etale += ajoute;
        ajoute.sqrt() / pas
    })
}

fn octets(valeurs: &[f32]) -> Vec<u8> {
    valeurs.iter().flat_map(|v| v.to_le_bytes()).collect()
}

impl Encre {
    /// `tuile` est le rang de sa tuile, plus un (0 : elle est déjà à l'écran).
    fn ecrire(&self, dans: &mut Vec<u8>, tuile: u32) {
        let ([g, h, d, b], [r, v, bl]) = (self.boite, self.lumiere);
        dans.extend(octets(&[g, h, d, b, r, v, bl, tuile as f32]));
    }
}

/// Une image d'un étage, et de quoi s'y écrire depuis sa source.
struct Etage {
    vue: wgpu::TextureView,
    liaison: wgpu::BindGroup,
}

/// Les images de cette taille d'écran : l'encre, puis deux passes par étage — un sens, puis l'autre.
struct Images {
    tailles: [(u32, u32); 3],
    encre: wgpu::TextureView,
    etages: Vec<Etage>,
    /// Les trois lueurs mêlées, et de quoi les poser.
    melee: Etage,
    pose: wgpu::BindGroup,
}

/// Les tracés, et ce qu'ils lisent.
struct Traces {
    encre: wgpu::RenderPipeline,
    encre_monde: wgpu::RenderPipeline,
    flou: wgpu::RenderPipeline,
    mele: wgpu::RenderPipeline,
    pose: wgpu::RenderPipeline,
}

/// **La passe de la lumière.** Rien n'y naît avant la première image qu'elle éclaire.
pub struct LumiereGpu {
    format: wgpu::TextureFormat,
    traces: Option<Traces>,
    calques: Option<Images>,
    /// Cette carte ne sait pas additionner dans une image à seize bits : elle garde la lueur d'une boîte.
    refusee: bool,
    reglage: wgpu::Buffer,
    lisse: wgpu::Sampler,
    ecran: Tampon,
    reserve: Reserve,
    table: Table,
    liaisons: Option<[wgpu::BindGroup; 2]>,
    /// Combien de lignes sont à l'écran hors des tuiles, et la parole de cette image.
    posees: u32,
    parole: f32,
    /// Combien de carreaux couvrent l'écran.
    carreaux: u32,
}

impl LumiereGpu {
    pub fn nouvelle(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            traces: None,
            calques: None,
            refusee: false,
            reglage: peripherique.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lumiere: reglage"),
                size: 48,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            lisse: peripherique.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("lumiere: lisse"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            ecran: Tampon::nouveau(peripherique, "lumiere: ecran", 0),
            reserve: Reserve::nouvelle(peripherique, "lumiere: monde", OCTETS_ENCRE as u64),
            table: Table::nouvelle(peripherique, "lumiere: tuiles"),
            liaisons: None,
            posees: 0,
            parole: 0.0,
            carreaux: 0,
        }
    }

    /// **Écrit ce que cette image éclaire**, et rend la parole que la lumière y tient : nulle si cette carte ne sait pas.
    pub fn preparer(
        &mut self,
        cible: (&wgpu::Device, &wgpu::Queue),
        ecran: (f32, f32),
        lumiere: &Lumiere,
    ) -> f32 {
        self.parole = 0.0;
        if lumiere.parole <= 0.0 || lumiere.densite <= 0.0 || self.refusee {
            return 0.0;
        }
        let tailles = tailles(ecran, lumiere.densite);
        if !self.accorder(cible, tailles) {
            return 0.0;
        }
        self.parole = lumiere.parole.min(1.0);
        let carreau = 4.0 * PAS * lumiere.densite;
        self.carreaux = (ecran.0 / carreau).ceil() as u32 * (ecran.1 / carreau).ceil() as u32;
        let [pres, moyen, loin] = LARGEURS;
        // Une lueur deux fois plus large compte deux fois moins : aucune ne prend le pas sur les autres.
        cible.1.write_buffer(
            &self.reglage,
            0,
            &octets(&[
                ecran.0,
                ecran.1,
                PAS * lumiere.densite,
                PORTEE * lumiere.densite,
                tailles[0].0 as f32,
                tailles[0].1 as f32,
                self.parole,
                0.0,
                1.0,
                pres / moyen,
                pres / loin,
                EXPOSITION,
            ]),
        );
        self.ecrire_les_lignes(cible, lumiere);
        self.parole
    }

    /// Les tracés et les images, à la taille de cet écran ; `false` si cette carte les refuse.
    fn accorder(
        &mut self,
        (peripherique, file): (&wgpu::Device, &wgpu::Queue),
        tailles: [(u32, u32); 3],
    ) -> bool {
        if self.traces.is_some() && self.calques.as_ref().is_some_and(|i| i.tailles == tailles) {
            return true;
        }
        // Un vieux téléphone sans image à seize bits le dirait en arrêtant Glucose : on le lui demande.
        let essai = peripherique.push_error_scope(wgpu::ErrorFilter::Validation);
        let traces = (self.traces.take()).unwrap_or_else(|| tracer(peripherique, self.format));
        let vers = (&traces, &self.reglage, &self.lisse);
        let images = preparer_les_images((peripherique, file), vers, tailles);
        if let Some(e) = pollster::block_on(essai.pop()) {
            crate::dire_erreur!("La lumière de loin n'est pas possible sur cette carte : {e}");
            self.refusee = true;
            return false;
        }
        (self.traces, self.calques) = (Some(traces), Some(images));
        self.liaisons = None;
        true
    }

    /// Les lignes hors des tuiles, puis celles que la carte ne connaît pas encore, et où chaque tuile se pose.
    fn ecrire_les_lignes(&mut self, cible: (&wgpu::Device, &wgpu::Queue), lumiere: &Lumiere) {
        let (peripherique, file) = cible;
        let mut dans = Vec::with_capacity(lumiere.encres.len() * OCTETS_ENCRE);
        for e in &lumiere.encres {
            e.ecrire(&mut dans, 0);
        }
        let mut refait = self.ecran.tenir(peripherique, dans.len() as u64);
        if !dans.is_empty() {
            file.write_buffer(&self.ecran.tampon, 0, &dans);
        }
        self.posees = lumiere.encres.len() as u32;
        let monde = &lumiere.monde;
        refait |= self.reserve.preparer(
            cible,
            &monde.visibles(),
            |i, dans| {
                let t = &monde.tuiles[i];
                for e in t.elements.iter() {
                    e.ecrire(dans, t.rang + 1);
                }
                t.elements.len() as u32
            },
            |i| monde.tuiles[i].cles.to_vec(),
        );
        refait |= self.table.ecrire(cible, monde.vue, monde.origines());
        let Some(traces) = self
            .traces
            .as_ref()
            .filter(|_| refait || self.liaisons.is_none())
        else {
            return;
        };
        let lier = |encres: &wgpu::Buffer| {
            lier(
                peripherique,
                &traces.encre,
                &[
                    self.reglage.as_entire_binding(),
                    encres.as_entire_binding(),
                    self.table.tampon.tampon.as_entire_binding(),
                    self.reserve.ordre.tampon.as_entire_binding(),
                ],
            )
        };
        self.liaisons = Some([lier(&self.ecran.tampon), lier(&self.reserve.tampon.tampon)]);
    }

    /// **Éclaire les petites images**, avant que la passe de l'écran ne s'ouvre.
    pub fn illuminer(&self, encodeur: &mut wgpu::CommandEncoder) {
        let (Some(traces), Some(images), Some([ecran, monde])) =
            (&self.traces, &self.calques, &self.liaisons)
        else {
            return;
        };
        if self.parole <= 0.0 {
            return;
        }
        {
            let mut passe = passe_sur(encodeur, &images.encre);
            for (trace, liaison, n) in [
                (&traces.encre, ecran, self.posees),
                (&traces.encre_monde, monde, self.reserve.a_dessiner()),
            ] {
                if n > 0 {
                    passe.set_pipeline(trace);
                    passe.set_bind_group(0, liaison, &[]);
                    passe.draw(0..6, 0..n);
                }
            }
        }
        let flous = images.etages.iter().map(|e| (e, &traces.flou));
        for (etage, trace) in flous.chain([(&images.melee, &traces.mele)]) {
            let mut passe = passe_sur(encodeur, &etage.vue);
            passe.set_pipeline(trace);
            passe.set_bind_group(0, &etage.liaison, &[]);
            passe.draw(0..3, 0..1);
        }
    }

    /// **Pose la lumière** dans la passe en cours : devant les photos, sous les mots.
    pub fn poser(&self, passe: &mut wgpu::RenderPass<'_>) {
        let (Some(traces), Some(images)) = (&self.traces, &self.calques) else {
            return;
        };
        if self.parole <= 0.0 {
            return;
        }
        passe.set_pipeline(&traces.pose);
        passe.set_bind_group(0, &images.pose, &[]);
        passe.draw(0..6, 0..self.carreaux);
    }
}

/// Une passe qui part d'une image noire : aucune n'a besoin de celle d'avant.
fn passe_sur<'e>(
    encodeur: &'e mut wgpu::CommandEncoder,
    vue: &wgpu::TextureView,
) -> wgpu::RenderPass<'e> {
    encodeur.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("lumiere"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: vue,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: super::passes::SANS_RELIRE,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// Lie ces ressources au tracé, dans l'ordre de leurs numéros.
fn lier(
    peripherique: &wgpu::Device,
    trace: &wgpu::RenderPipeline,
    ressources: &[wgpu::BindingResource<'_>],
) -> wgpu::BindGroup {
    let entries: Vec<wgpu::BindGroupEntry<'_>> = (ressources.iter().zip(0..))
        .map(|(r, binding)| wgpu::BindGroupEntry {
            binding,
            resource: r.clone(),
        })
        .collect();
    peripherique.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("lumiere"),
        layout: &trace.get_bind_group_layout(0),
        entries: &entries,
    })
}

/// La disposition d'un nuanceur : ce qu'il lit, dans l'ordre, et à quel moment.
fn disposition(
    peripherique: &wgpu::Device,
    lus: &[(wgpu::ShaderStages, wgpu::BindingType)],
) -> wgpu::BindGroupLayout {
    let entries: Vec<wgpu::BindGroupLayoutEntry> = (lus.iter().zip(0..))
        .map(|(&(visibility, ty), binding)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        })
        .collect();
    peripherique.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("lumiere"),
        entries: &entries,
    })
}

/// Un tampon que le nuanceur lit : réglages, ou liste.
fn tampon(ty: wgpu::BufferBindingType) -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

/// Les tracés : les lignes de l'écran, celles du monde, le flou, le mélange, la pose.
fn tracer(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> Traces {
    use wgpu::ShaderStages as S;
    let reglage = tampon(wgpu::BufferBindingType::Uniform);
    let liste = tampon(wgpu::BufferBindingType::Storage { read_only: true });
    let lisse = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let image = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let au_sommet = [reglage, liste, liste, liste].map(|t| (S::VERTEX, t));
    let encre = disposition(peripherique, &au_sommet);
    let flou = disposition(
        peripherique,
        &[reglage, lisse, image].map(|t| (S::FRAGMENT, t)),
    );
    let lus = [reglage, lisse, image, image, image].map(|t| (S::FRAGMENT, t));
    let mele = disposition(peripherique, &lus);
    let lus = [reglage, lisse, image].map(|t| (S::VERTEX_FRAGMENT, t));
    let pose = disposition(peripherique, &lus);
    let somme = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    };
    let somme = Some(wgpu::BlendState {
        color: somme,
        alpha: somme,
    });
    let dessus = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
    let trace = |titre, entree, lus, vers| un_trace(peripherique, (titre, entree), lus, vers);
    Traces {
        encre: trace("ENCRE", "vs", &encre, (FORMAT, somme)),
        encre_monde: trace("ENCRE", "vs_monde", &encre, (FORMAT, somme)),
        flou: trace("FLOU", "vs", &flou, (FORMAT, None)),
        mele: trace("MELE", "vs", &mele, (FORMAT, None)),
        pose: trace("POSE", "vs", &pose, (format, dessus)),
    }
}

fn un_trace(
    peripherique: &wgpu::Device,
    (titre, entree): (&str, &str),
    lus: &wgpu::BindGroupLayout,
    (format, blend): (wgpu::TextureFormat, Option<wgpu::BlendState>),
) -> wgpu::RenderPipeline {
    let module = peripherique.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(titre),
        source: wgpu::ShaderSource::Wgsl(nuanceur(titre).into()),
    });
    let agencement = peripherique.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(titre),
        bind_group_layouts: &[Some(lus)],
        immediate_size: 0,
    });
    peripherique.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(titre),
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
                blend,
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

/// Les images de cet écran, chacune liée à celle qu'elle floute.
fn preparer_les_images(
    (peripherique, file): (&wgpu::Device, &wgpu::Queue),
    (traces, reglage, lisse): (&Traces, &wgpu::Buffer, &wgpu::Sampler),
    tailles: [(u32, u32); 3],
) -> Images {
    let encre = une_image(peripherique, tailles[0]);
    let mut etages: Vec<Etage> = Vec::with_capacity(6);
    for (taille, sigma) in tailles.into_iter().zip(ecarts()) {
        for sens in [(1.0, 0.0), (0.0, 1.0)] {
            let pas = [sens.0 / taille.0 as f32, sens.1 / taille.1 as f32];
            let flou = peripherique.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lumiere: flou"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            file.write_buffer(&flou, 0, &octets(&[pas[0], pas[1], sigma, 0.0]));
            let source = etages.last().map_or(&encre, |e| &e.vue);
            let liaison = lier(
                peripherique,
                &traces.flou,
                &[
                    flou.as_entire_binding(),
                    wgpu::BindingResource::Sampler(lisse),
                    wgpu::BindingResource::TextureView(source),
                ],
            );
            let vue = une_image(peripherique, taille);
            etages.push(Etage { vue, liaison });
        }
    }
    let lueur = |i: usize| wgpu::BindingResource::TextureView(&etages[i].vue);
    let lues = [
        reglage.as_entire_binding(),
        wgpu::BindingResource::Sampler(lisse),
        lueur(1),
        lueur(3),
        lueur(5),
    ];
    let melee = Etage {
        liaison: lier(peripherique, &traces.mele, &lues),
        vue: une_image(peripherique, tailles[0]),
    };
    let lues = [
        reglage.as_entire_binding(),
        wgpu::BindingResource::Sampler(lisse),
        wgpu::BindingResource::TextureView(&melee.vue),
    ];
    let pose = lier(peripherique, &traces.pose, &lues);
    Images {
        tailles,
        encre,
        etages,
        melee,
        pose,
    }
}

fn une_image(peripherique: &wgpu::Device, (width, height): (u32, u32)) -> wgpu::TextureView {
    let texture = peripherique.create_texture(&wgpu::TextureDescriptor {
        label: Some("lumiere"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

#[cfg(test)]
mod tests;
