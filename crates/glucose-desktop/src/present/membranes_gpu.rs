//! **Les membranes sur la carte** : la loi du noyau, évaluée en chaque pixel (MEMB-FORME-1).
//!
//! # Pourquoi cette passe existe
//!
//! La chronique du 25/09 : une membrane qui remplit l'écran coûtait **23 ms en médiane** au
//! processeur (trois remplissages anticrénelés de l'écran entier), et sa seule présence
//! faisait exister la couche du dessous — quinze mébioctets effacés puis envoyés à chaque
//! image. Le fond et les lueurs avaient déjà quitté cette couche pour la carte (fiche 22) ; la
//! forme des membranes les y rejoint, et la couche du dessous ne porte plus que leurs titres,
//! leurs réglettes et leurs poignées.
//!
//! # Le nuanceur est la loi, pas une approximation de la loi
//!
//! [`glucose_core::membrane_forme`] écrit la membrane comme **un seul champ d'opacité** —
//! quatre couches d'une même teinte se composent en `A = 1 − Π (1 − αₖ·couvertureₖ)` — sur
//! des rectangles aux coins circulaires dont la distance signée est exacte. Le nuanceur
//! recopie ces fonctions ligne pour ligne, en `f32` comme le noyau, dans le même ordre : ce
//! qui sépare les deux voies est l'arrondi de l'écriture, et l'épreuve le borne.
//!
//! Une membrane est un anneau de quatre quads, son enveloppe moins ce que son intérieur ne montre
//! pas ([`creuse`]) ; aucun tampon de sommets.
//!
//! # Le sol, puis les frontières (REGION-1, fiche 105)
//!
//! Les champs des régions arrivent en deux listes, écrites l'une après l'autre dans le même
//! tampon : le sol se pose avant la grille et les zones, les frontières après — deux tracés du
//! même tampon, l'ordre du processeur.

use glucose_core::membrane_forme::Membrane;

/// Ce qu'une membrane occupe dans le tampon : treize `vec4`.
const OCTETS_MEMBRANE: usize = 13 * 16;

/// **L'intérieur de cette membrane se verra-t-il ?** Non dans deux cas, exacts tous les deux :
///
/// * elle n'est qu'un trait — sa loi y vaut zéro ;
/// * `apres`, posée juste après elle, est pleine sur la même forme : là où son corps couvre un
///   pixel entier, `source + destination × (1 − 1)` efface ce qu'elle y aurait mis.
fn creuse(m: &Membrane, apres: Option<&Membrane>) -> bool {
    m.remplissages.iter().all(|(_, alpha)| *alpha <= 0.0)
        || apres.is_some_and(|a| {
            a.remplissages
                .iter()
                .any(|(forme, alpha)| *alpha >= 1.0 && *forme == m.bord.forme)
        })
}

/// Écrit une membrane dans l'ordre des champs du nuanceur.
fn ecrire(m: &Membrane, creuse: bool, dans: &mut Vec<u8>) {
    let mut pousser = |v: f32| dans.extend_from_slice(&v.to_le_bytes());
    let formes = [
        m.remplissages[0].0,
        m.remplissages[1].0,
        m.remplissages[2].0,
        m.bord.forme,
    ];
    for f in &formes {
        for v in [f.gauche, f.haut, f.droite, f.bas] {
            pousser(v);
        }
    }
    for f in &formes {
        pousser(f.rayon);
    }
    for v in [
        m.remplissages[0].1,
        m.remplissages[1].1,
        m.remplissages[2].1,
        m.bord.alpha,
    ] {
        pousser(v);
    }
    let tiret = m.bord.pointille.map_or(0.0, |p| p.tiret);
    for v in [m.bord.demi_largeur, tiret, f32::from(u8::from(creuse)), 0.0] {
        pousser(v);
    }
    let pointille = m
        .bord
        .pointille
        .unwrap_or(glucose_core::membrane_forme::Pointille {
            tiret: 0.0,
            phases: [0.0; 8],
            restes: [0.0; 8],
        });
    for v in pointille.phases.into_iter().chain(pointille.restes) {
        pousser(v);
    }
    for v in [m.teinte[0], m.teinte[1], m.teinte[2], 0.0] {
        pousser(v);
    }
    let e = m.enveloppe();
    for v in [e.gauche, e.haut, e.droite, e.bas] {
        pousser(v);
    }
}

/// La loi des rectangles arrondis, commune à la brume des cartes (fiche 73), puis la membrane.
const NUANCEUR: &str = concat!(
    include_str!("arrondi.wgsl"),
    include_str!("membranes_gpu/membranes.wgsl")
);

/// La passe des membranes : un quad par membrane, un nuanceur, aucun tampon de sommets.
pub struct Membranes {
    pipeline: wgpu::RenderPipeline,
    disposition: wgpu::BindGroupLayout,
    liaison: wgpu::BindGroup,
    tampon: wgpu::Buffer,
    ecran: wgpu::Buffer,
    /// Combien de membranes le tampon peut porter avant d'être refait.
    capacite: usize,
    /// Combien [`Membranes::preparer`] en a retenues pour cette image, sol et frontières.
    posees: usize,
    /// Combien d'entre elles sont le sol des régions — les premières du tampon.
    sol: usize,
}

/// Combien de membranes le tampon porte au départ — il grandit si l'écran en demande plus.
const MEMBRANES_AU_DEPART: usize = 32;

impl Membranes {
    pub fn nouvelles(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let disposition = Self::disposition(peripherique);
        let pipeline = Self::pipeline(peripherique, format, &disposition);
        let tampon = Self::tampon(peripherique, MEMBRANES_AU_DEPART);
        let ecran = peripherique.create_buffer(&wgpu::BufferDescriptor {
            label: Some("membranes: ecran"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let liaison = Self::liaison(peripherique, &disposition, &tampon, &ecran);
        Self {
            pipeline,
            disposition,
            liaison,
            tampon,
            ecran,
            capacite: MEMBRANES_AU_DEPART,
            posees: 0,
            sol: 0,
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
        peripherique.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("membranes"),
            entries: &[
                entree(
                    0,
                    wgpu::ShaderStages::VERTEX_FRAGMENT,
                    wgpu::BufferBindingType::Storage { read_only: true },
                ),
                entree(
                    1,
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
            label: Some("membranes"),
            source: wgpu::ShaderSource::Wgsl(NUANCEUR.into()),
        });
        let agencement = peripherique.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("membranes"),
            bind_group_layouts: &[Some(disposition)],
            immediate_size: 0,
        });
        peripherique.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("membranes"),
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
                    // Source-over en prémultiplié, dans l'ordre des instances : deux
                    // membranes imbriquées se composent comme le processeur les peint.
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
            label: Some("membranes: formes"),
            size: (combien.max(1) * OCTETS_MEMBRANE) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn liaison(
        peripherique: &wgpu::Device,
        disposition: &wgpu::BindGroupLayout,
        tampon: &wgpu::Buffer,
        ecran: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        peripherique.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("membranes"),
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
            ],
        })
    }

    /// **Écrit les champs des régions dans le tampon** : le sol, puis les frontières. À appeler
    /// avant d'ouvrir la passe.
    pub fn preparer(
        &mut self,
        peripherique: &wgpu::Device,
        file: &wgpu::Queue,
        ecran: (f32, f32),
        (sol, frontieres): (&[Membrane], &[Membrane]),
    ) {
        self.sol = sol.len();
        self.posees = sol.len() + frontieres.len();
        if self.posees == 0 {
            return;
        }
        if self.posees > self.capacite {
            // Par doublements, comme les lueurs : il cesse de grandir en quelques images.
            self.capacite = self.posees.next_power_of_two();
            self.tampon = Self::tampon(peripherique, self.capacite);
            self.liaison =
                Self::liaison(peripherique, &self.disposition, &self.tampon, &self.ecran);
        }
        let mut octets = Vec::with_capacity(self.posees * OCTETS_MEMBRANE);
        for (rang, m) in sol.iter().enumerate() {
            ecrire(m, creuse(m, sol.get(rang + 1)), &mut octets);
        }
        for m in frontieres {
            ecrire(m, creuse(m, None), &mut octets);
        }
        file.write_buffer(&self.tampon, 0, &octets);
        let mut cadre = Vec::with_capacity(16);
        for v in [ecran.0, ecran.1, 0.0, 0.0] {
            cadre.extend_from_slice(&v.to_le_bytes());
        }
        file.write_buffer(&self.ecran, 0, &cadre);
    }

    /// **Pose dans la passe en cours le sol des régions** que [`Membranes::preparer`] a reçu.
    pub fn poser_le_sol(&self, passe: &mut wgpu::RenderPass<'_>) {
        self.poser(passe, 0..self.sol);
    }

    /// **Pose dans la passe en cours les frontières des régions**, après le sol.
    pub fn poser_les_frontieres(&self, passe: &mut wgpu::RenderPass<'_>) {
        self.poser(passe, self.sol..self.posees);
    }

    fn poser(&self, passe: &mut wgpu::RenderPass<'_>, rangs: std::ops::Range<usize>) {
        let (Ok(debut), Ok(fin)) = (u32::try_from(rangs.start), u32::try_from(rangs.end)) else {
            return;
        };
        if debut >= fin {
            return;
        }
        passe.set_pipeline(&self.pipeline);
        passe.set_bind_group(0, &self.liaison, &[]);
        passe.draw(0..24, debut..fin);
    }
}

#[cfg(test)]
mod tests;
