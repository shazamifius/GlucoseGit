//! **Aucune boucle d'un nuanceur ne tourne sans fin** (🐞 483, fiche 655) : une carte arrêtée arrête un téléphone entier. Une borne
//! est un nombre écrit, ou passe par la fonction `tours` de son nuanceur, qui plafonne ce qu'elle lit en mémoire.

use crate::present::banc_gpu;

/// Le point qu'écrit `EXPR`, un `u32` : ses quatre octets sont les quatre couleurs.
const LECTEUR: &str = "
@vertex
fn vs_lecteur(@builtin(vertex_index) v: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(v & 1u) * 4.0 - 1.0, f32(v >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment
fn fs_lecteur() -> @location(0) vec4<f32> {
    return unpack4x8unorm(EXPR);
}
";

/// **Ce que vaut cette expression dans ce nuanceur**, calculé par la carte, ses tampons liés.
pub fn vaut(
    (peripherique, file): (&wgpu::Device, &wgpu::Queue),
    nuanceur: &str,
    (disposition, liaison): (&wgpu::BindGroupLayout, &wgpu::BindGroup),
    expression: &str,
) -> Option<u32> {
    let source = format!("{nuanceur}{}", LECTEUR.replace("EXPR", expression));
    let module = peripherique.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("lecteur"),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });
    let agencement = peripherique.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("lecteur"),
        bind_group_layouts: &[Some(disposition)],
        immediate_size: 0,
    });
    let pipeline = peripherique.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("lecteur"),
        layout: Some(&agencement),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_lecteur"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_lecteur"),
            targets: &[Some(banc_gpu::FORMAT.into())],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let cible = banc_gpu::cible(peripherique, (1, 1));
    let vue = cible.create_view(&Default::default());
    let mut encodeur = peripherique.create_command_encoder(&Default::default());
    banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| {
        p.set_pipeline(&pipeline);
        p.set_bind_group(0, liaison, &[]);
        p.draw(0..3, 0..1);
    });
    file.submit(Some(encodeur.finish()));
    let lu = banc_gpu::relire(peripherique, file, &cible, (1, 1))?;
    Some(u32::from_le_bytes(lu.data().try_into().ok()?))
}

/// Chaque boucle de ce nuanceur : ce qui la précède dans sa fonction, et sa borne, ce qui suit le `<` de sa condition ; vide, si elle
/// n'en a pas de cette forme.
fn boucles(source: &str) -> Vec<(Vec<&str>, &str)> {
    let (mut fonction, mut vues) = (Vec::new(), Vec::new());
    for ligne in source.lines().map(str::trim) {
        if ligne.starts_with("fn ") {
            fonction.clear();
        }
        let boucle = ["for (var", "for (;", "while (", "loop {"];
        if boucle.iter().any(|d| ligne.starts_with(d)) {
            let condition = ligne.split(';').nth(1).unwrap_or("");
            let borne = condition.split_once(" < ").map_or("", |(_, b)| b.trim());
            vues.push((fonction.clone(), borne));
        }
        fonction.push(ligne);
    }
    vues
}

/// Cette borne est-elle un nombre écrit, ou le résultat de `tours` dans la même fonction ?
fn tenue(avant: &[&str], borne: &str) -> bool {
    let ecrit = borne.trim_end_matches('u').parse::<u32>().is_ok();
    let par_tours = format!("let {borne} = tours(");
    ecrit || !borne.is_empty() && avant.iter().any(|l| l.starts_with(&par_tours))
}

/// **Tombe si une boucle de ce nuanceur lit sa borne nue**, et rend combien il en a. Toute épreuve qui forge un compte faux passe
/// d'abord par ici : sans borne, elle figerait la carte de la machine qui la joue.
pub fn verifier(ou: &str, source: &str) -> usize {
    let boucles = boucles(source);
    for (avant, borne) in &boucles {
        assert!(tenue(avant, borne), "{ou} : une boucle jusqu'à « {borne} »");
    }
    boucles.len()
}

/// La garde elle-même : une borne lue nue tombe, même quand une autre fonction borne le même nom.
#[test]
fn bug_483_la_garde_voit_une_borne_nue() {
    let nuanceur = |declare: &str, boucle: &str| {
        format!("fn a() {{\n  let n = tours(x);\n}}\nfn b() {{\n  {declare}\n  {boucle}\n}}\n")
    };
    let juste = |declare, boucle| {
        let source = nuanceur(declare, boucle);
        let vues = boucles(&source);
        assert_eq!(vues.len(), 1);
        tenue(&vues[0].0, vues[0].1)
    };
    let jusqu_a_n = "for (var k = 0u; k < n; k = k + 1u) {";
    assert!(juste("let n = tours(x);", jusqu_a_n));
    assert!(juste("", "for (var k = 0; k < 4; k = k + 1) {"));
    assert!(!juste("let n = x;", jusqu_a_n));
    assert!(!juste("let n = max(tours(x), y);", jusqu_a_n));
    assert!(!juste("", jusqu_a_n), "l'autre fonction seule le borne");
    assert!(!juste("let n = tours(x);", "loop {"));
}

/// **Chaque boucle de chaque nuanceur a sa borne**, y compris celle qu'on écrira demain.
#[test]
fn bug_483_aucune_boucle_d_un_nuanceur_ne_lit_sa_borne_nue() {
    let mut dossiers = vec![std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/present"
    ))];
    let mut vues = 0;
    while let Some(dossier) = dossiers.pop() {
        for f in std::fs::read_dir(&dossier).expect("le dossier").flatten() {
            let chemin = f.path();
            if chemin.is_dir() {
                dossiers.push(chemin);
                continue;
            }
            // Les nuanceurs vivent dans leurs fichiers, ou dans le Rust qui les porte.
            let source = std::fs::read_to_string(&chemin).unwrap_or_default();
            if !source.contains("@fragment") {
                continue;
            }
            vues += verifier(&chemin.display().to_string(), &source);
        }
    }
    assert!(vues >= 3, "les boucles ne se lisent plus : {vues}");
}
