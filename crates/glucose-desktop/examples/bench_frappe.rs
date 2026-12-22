//! **Ce qu'une frappe coûte dans un long texte** (🐞 185) : la mise en page et la peinture,
//! chacune à part.
//!
//! ```text
//! cargo run --release -p glucose-desktop --example bench_frappe [signes] [document] [script]
//! ```
//!
//! La fiche 414 a mesuré la carte entière : 5 000 signes, 7,8 ms en médiane par frappe au
//! téléphone virtuel. Ce banc dit **où** ce temps part : chaque frappe ajoute une lettre au
//! texte d'une carte, puis on chronomètre la mise en page seule (`card_text_layout`, en mode
//! source, celui de la saisie), puis l'image entière (`rendre_les_couches`, qui refait la mise
//! en page parce que la clé a changé), puis la peinture de la texture de la carte
//! (`Composant::rendre`, la mise en page alors retenue).
//!
//! **Par le vrai chemin, la saisie ouverte** (🐞 185, A1, fiche 422) : la texture de la carte se
//! demande à `Confie::pixels`, comme la présentation la demande — la carte en saisie s'y refait
//! depuis sa dernière texture. Trois cas : la frappe **à la fin**, **au milieu**, et **un paragraphe
//! vide ajouté puis retiré en haut** (le pire : tout ce qui suit se décale). Le même fichier se
//! compile sur le code d'avant A1 pour comparer deux binaires en alternance.

use glucose_core::store::Store;
use glucose_core::types::Viewport;
use glucose_desktop::interactions::tools::text_card;
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::renderer::card::card_text_layout;
use glucose_desktop::renderer::richtext::TextMode;
use glucose_desktop::renderer::{Regard, Renderer};
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1080, 2400);
const FRAPPES: usize = 200;
const LARGEUR: f32 = 420.0;

fn texte(signes: usize) -> String {
    if std::env::args().any(|a| a == "script") {
        return script(signes);
    }
    let phrase =
        "Une phrase ordinaire, avec **du gras** et un peu de *penché*, qui revient à la ligne. ";
    let mut t = String::new();
    while t.chars().count() < signes {
        t.push_str(phrase);
        if t.chars().count() % 700 < phrase.len() {
            t.push_str("\n\n");
        }
    }
    t
}

/// Un script de Maya d'autant de signes : `script`, pour les numéros de ligne et les couleurs (fiches 470 et 472).
fn script(signes: usize) -> String {
    let bout =
        "def range(noms, pas=2.5):\n    # les joints de l'épaule\n    for nom in noms:\n        \
                cmds.setAttr(nom + '.radius', pas * 10)\n    return None\n\n";
    let code = bout.repeat(signes.div_ceil(bout.len()));
    glucose_core::file_kind::as_markdown("joints.py", &code, false)
}

/// Les centiles des frappes, **la première écartée** : le banc n'a rendu aucune image en saisie
/// avant elle, quand l'application, elle, a déjà rendu la carte en ouvrant la saisie.
fn centiles(v: Vec<f64>) -> String {
    let v = v[1..].to_vec();
    let mut rangs: Vec<usize> = (0..v.len()).collect();
    rangs.sort_by(|&a, &b| v[b].total_cmp(&v[a]));
    let pires: Vec<String> = rangs[..3].iter().map(|&i| format!("n°{}", i + 1)).collect();
    let mut v = v;
    v.sort_by(f64::total_cmp);
    let c = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    format!(
        "médiane {:6.2} ms   p99 {:6.2}   pire {:6.2} ({})",
        c(0.5),
        c(0.99),
        c(1.0),
        pires.join(", ")
    )
}

/// Où la frappe `i` tombe, et ce qu'elle fait : `(où, octets retirés, ce qu'on met)`.
fn frappe(cas: &str, corps: &str, i: usize) -> (usize, usize, &'static str) {
    let lettre = if i % 6 == 5 { " " } else { "a" };
    let bord = |o: usize| {
        (0..=o)
            .rev()
            .find(|&k| corps.is_char_boundary(k))
            .unwrap_or(0)
    };
    // Dans un script, la frappe tombe dans son code.
    let ici = glucose_core::file_kind::code_range(corps).unwrap_or(0..corps.len());
    match cas {
        "fin" => (ici.end, 0, lettre),
        "milieu" => (bord(corps.len() / 2), 0, lettre),
        // Un paragraphe vide ajouté puis retiré tout en haut : le compte des lignes change à
        // chaque frappe, et tout ce qui suit se décale — le pire cas.
        _ if i.is_multiple_of(2) => (ici.start, 0, "\n\n"),
        _ => (ici.start, 2, ""),
    }
}

fn main() {
    let signes: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(5_000);
    let mut renderer = Renderer::new();
    for (cas, echelle) in ["fin", "milieu", "haut"]
        .into_iter()
        .flat_map(|c| [(c, 1.0f64), (c, 1.6)])
    {
        mesurer(&mut renderer, signes, cas, echelle);
    }
}

fn mesurer(renderer: &mut Renderer, signes: usize, cas: &str, echelle: f64) {
    {
        let mut store = Store::new("frappe");
        let board = store.project.active_board_id.clone();
        let mut corps = texte(signes);
        let carte = text_card(
            &renderer.typography,
            &renderer.math,
            "long",
            0.0,
            0.0,
            corps.clone(),
        );
        store.add_annotation(&board, carte);
        store.clear_selection();
        store.set_viewport(
            &board,
            Viewport {
                x: 10.0,
                y: 10.0,
                scale: echelle,
            },
        );
        let mut dessous = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
        let mut dessus = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
        let mut ui = UiState::new();
        let guides = glucose_core::smart_align::SnapGuides::default();
        let (mut mise_en_page, mut image, mut peinture) = (Vec::new(), Vec::new(), Vec::new());
        let mut pixels = (0, 0);
        for i in 0..FRAPPES {
            let (ou, retirer, mettre) = frappe(cas, &corps, i);
            corps.replace_range(ou..ou + retirer, mettre);
            // La saisie garde le texte chez elle : le document ne le reçoit qu'à la validation
            // (`commit_editing`). `document` le lui écrit à chaque lettre, pour en voir le prix.
            if std::env::args().any(|a| a == "document") {
                store.ecrire_le_texte(&board, "long", &corps);
            }
            let saisie = glucose_desktop::renderer::TextEditSession {
                ann_id: "long".into(),
                buffer: corps.clone(),
                selection: glucose_core::text::Selection::at(ou + mettre.len()),
                goal_x: None,
                blink_timer: Instant::now(),
                curseur_visible: true,
            };

            let t = Instant::now();
            let l = card_text_layout(
                &renderer.typography,
                &renderer.math,
                &corps,
                LARGEUR,
                TextMode::Source,
            );
            mise_en_page.push(t.elapsed().as_secs_f64() * 1000.0);
            std::hint::black_box(l);

            let t = Instant::now();
            let confie = renderer.rendre_les_couches(
                &mut dessous.as_mut(),
                &mut dessus.as_mut(),
                &store,
                (&mut ui, Pointer { x: 0.0, y: 0.0 }),
                SceneOverlay {
                    editing: Some(&saisie),
                    ..SceneOverlay::sans_rien(&guides)
                },
                Regard {
                    degradation_permise: false,
                    en_mouvement: false,
                    repos: None,
                },
            );
            image.push(t.elapsed().as_secs_f64() * 1000.0);

            let t = Instant::now();
            for tex in confie.textures() {
                if confie.composant(&tex.cle).is_some() {
                    if let Some(p) = confie.pixels(renderer, &tex.cle) {
                        let p = p.vue();
                        pixels = (p.width(), p.height());
                    }
                }
            }
            peinture.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "{signes} signes, {cas}, échelle {echelle}, texture {} × {} px",
            pixels.0, pixels.1
        );
        println!("  mise en page seule      {}", centiles(mise_en_page));
        println!("  image (rendre_les_couches) {}", centiles(image));
        println!("  peinture des textures   {}", centiles(peinture));
    }
}
