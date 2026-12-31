//! **Les lumières des essais, sur la carte graphique** (fiche 715) : posées juste après les lueurs. Tant qu'aucun essai n'éclaire
//! rien, cette passe n'a ni nuanceur, ni tampon, et ne pose rien.
//!
//! La loi est celle de [`crate::renderer::essais`], récrite pour elle : une épreuve compare les deux images.

use crate::renderer::essais::grain::{bruit, COTE};
use crate::renderer::essais::{Lumiere, VECTEURS};

const NUANCEUR: &str = concat!(
    include_str!("arrondi.wgsl"),
    include_str!("essais_gpu/commun.wgsl"),
    include_str!("essais_gpu/fenetre.wgsl"),
    include_str!("essais_gpu/tube.wgsl"),
    include_str!("essais_gpu/trace.wgsl"),
);

const OCTETS: usize = VECTEURS * 16;

pub struct EssaisGpu {
    format: wgpu::TextureFormat,
    outils: Option<Outils>,
    /// Les traces, puis les autres.
    traces: u32,
    posees: u32,
}

/// Ce qui naît à la première lumière.
struct Outils {
    pipeline: wgpu::RenderPipeline,
    ecran: wgpu::Buffer,
    tampon: wgpu::Buffer,
    bruit: wgpu::TextureView,
    liaison: wgpu::BindGroup,
    capacite: usize,
}

impl EssaisGpu {
    pub fn nouveaux(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            outils: None,
            traces: 0,
            posees: 0,
        }
    }

    /// **Écrit les lumières de cette image**, avant d'ouvrir la passe.
    pub fn preparer(
        &mut self,
        (peripherique, file): (&wgpu::Device, &wgpu::Queue),
        ecran: (f32, f32),
        lumieres: &[Lumiere],
    ) {
        self.posees = lumieres.len() as u32;
        self.traces = lumieres.iter().take_while(|l| l.sous_les_photos()).count() as u32;
        if lumieres.is_empty() {
            return;
        }
        let assez = |o: &Outils| o.capacite >= lumieres.len();
        if !self.outils.as_ref().is_some_and(assez) {
            let (pipeline, bruit) = match self.outils.take() {
                Some(o) => (o.pipeline, o.bruit),
                None => (
                    pipeline_neuf(peripherique, self.format),
                    envoyer_le_bruit(peripherique, file),
                ),
            };
            let capacite = lumieres.len().next_power_of_two();
            self.outils = Some(Outils::nouveaux(peripherique, (pipeline, bruit), capacite));
        }
        let Some(outils) = &self.outils else {
            return;
        };
        let mut octets = Vec::with_capacity(lumieres.len() * OCTETS);
        for v in lumieres.iter().flat_map(Lumiere::en_vecteurs).flatten() {
            octets.extend_from_slice(&v.to_le_bytes());
        }
        file.write_buffer(&outils.tampon, 0, &octets);
        let cadre: Vec<u8> = [ecran.0, ecran.1, 0.0, 0.0]
            .iter()
            .flat_map(|v: &f32| v.to_le_bytes())
            .collect();
        file.write_buffer(&outils.ecran, 0, &cadre);
    }

    /// **Les traces, sous les photos.**
    pub fn poser_les_traces(&self, passe: &mut wgpu::RenderPass<'_>) {
        self.poser_la_suite(passe, 0..self.traces);
    }

    /// **Les autres, juste après les lueurs.**
    pub fn poser(&self, passe: &mut wgpu::RenderPass<'_>) {
        self.poser_la_suite(passe, self.traces..self.posees);
    }

    fn poser_la_suite(&self, passe: &mut wgpu::RenderPass<'_>, suite: std::ops::Range<u32>) {
        let Some(outils) = self.outils.as_ref().filter(|_| !suite.is_empty()) else {
            return;
        };
        passe.set_pipeline(&outils.pipeline);
        passe.set_bind_group(0, &outils.liaison, &[]);
        passe.draw(0..24, suite);
    }
}

impl Outils {
    fn nouveaux(
        peripherique: &wgpu::Device,
        (pipeline, bruit): (wgpu::RenderPipeline, wgpu::TextureView),
        capacite: usize,
    ) -> Self {
        let tampon = |octets, usage| {
            peripherique.create_buffer(&wgpu::BufferDescriptor {
                label: Some("essais"),
                size: octets,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let ecran = tampon(16, wgpu::BufferUsages::UNIFORM);
        let lumieres = tampon((capacite * OCTETS) as u64, wgpu::BufferUsages::STORAGE);
        let entre_deux = peripherique.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("essais"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let liaison = peripherique.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("essais"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: lumieres.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: ecran.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&bruit),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&entre_deux),
                },
            ],
        });
        Self {
            pipeline,
            ecran,
            tampon: lumieres,
            bruit,
            liaison,
            capacite,
        }
    }
}

/// L'image de bruit du grain, la même que celle du processeur.
fn envoyer_le_bruit(peripherique: &wgpu::Device, file: &wgpu::Queue) -> wgpu::TextureView {
    let taille = wgpu::Extent3d {
        width: COTE as u32,
        height: COTE as u32,
        depth_or_array_layers: 1,
    };
    let texture = peripherique.create_texture(&wgpu::TextureDescriptor {
        label: Some("grain des essais"),
        size: taille,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let rangs = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(4 * COTE as u32),
        rows_per_image: None,
    };
    file.write_texture(texture.as_image_copy(), bruit().octets(), rangs, taille);
    texture.create_view(&Default::default())
}

fn pipeline_neuf(peripherique: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = peripherique.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("essais"),
        source: wgpu::ShaderSource::Wgsl(NUANCEUR.into()),
    });
    peripherique.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("essais"),
        layout: None,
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
