//! **🐞 164 — l'image comptée sans l'attente de l'écran** : un épisode dit sa durée entière, et
//! aussi son travail, une fois retiré ce que la chaîne d'images a fait attendre.

use super::enregistrement::Carte;
use super::BoiteNoire;
use crate::chronique::Geste;
use crate::epreuve::Dossier;
use glucose_core::persist::tauri::{json, Valeur};

/// Les épisodes de cette session, relus.
fn episodes(b: BoiteNoire) -> Vec<Valeur> {
    let chemin = b.chemin().to_path_buf();
    b.clore();
    std::fs::read_to_string(chemin)
        .expect("session lisible")
        .lines()
        .filter_map(|l| json::lire(l).ok())
        .filter(|v| v.texte("type") == Some("episode"))
        .collect()
}

/// Cinq images d'un même geste : 16,4 ms chacune, dont 3 pour demander une image libre et 7,4
/// pour la rendre ; rend les épisodes de la session.
fn cinq_images(mut b: BoiteNoire) -> Vec<Valeur> {
    let noms: &[&str] = &["acquerir", "textures", "soumettre", "present"];
    for _ in 0..5 {
        b.image(
            Geste::DeplacerLaVue,
            16_400,
            (noms, &[3_000, 4_000, 2_000, 7_400]),
        );
    }
    episodes(b)
}

fn carte(presentation: Option<&'static str>) -> Carte {
    Carte {
        moteur: "vulkan",
        genre: "integree",
        fabricant: 0x13B5,
        modele: 0,
        plafond: 4096,
        presentation,
        pilote: None,
    }
}

/// **Sous `fifo` à 60 Hz, une image de 16,4 ms peut n'en avoir travaillé que 6** : 3 ms pour
/// demander une image libre, 7,4 pour la rendre — l'attente du balayage. L'épisode garde sa
/// médiane entière (16 400) et dit son travail (6 000) ; un poste qui dessine ne se retire pas.
#[test]
fn test_164_l_episode_dit_son_travail_sans_l_attente_de_l_ecran() {
    let d = Dossier::nouveau("attente");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.carte(carte(Some("fifo")));
    let e = cinq_images(b);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].entier("median_us"), Some(16_400));
    assert_eq!(e[0].entier("travail_median_us"), Some(6_000));
    assert_eq!(e[0].entier("travail_p99_us"), Some(6_000));
}

/// **Sans chaîne d'images, rien ne se retire** : le `present` du processeur remet un tampon au
/// système, c'est du travail ; une session dont aucune carte ne présente garde son travail
/// entier, comme celle dont la carte n'a pas de façon de présenter.
#[test]
fn test_164_sans_chaine_d_images_le_travail_est_l_image_entiere() {
    let d = Dossier::nouveau("attente-sans-chaine");
    let (b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    let e = cinq_images(b);
    assert_eq!(e[0].entier("travail_median_us"), Some(16_400));
    let d = Dossier::nouveau("attente-carte-sans-chaine");
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.carte(carte(None));
    let e = cinq_images(b);
    assert_eq!(e[0].entier("travail_median_us"), Some(16_400));
}

/// **Chaque façon de présenter que Glucose peut écrire, le serveur la connaît** (🐞 164) : un
/// nom qu'il ignore ferait refuser la session entière.
#[test]
fn test_164_le_serveur_connait_chaque_facon_de_presenter() {
    use wgpu::PresentMode as M;
    let serveur = include_str!("../../../../outils/telemetrie/src/valider.js");
    let liste = serveur
        .lines()
        .find(|l| l.trim_start().starts_with("presentation: ["))
        .expect("la liste du serveur");
    let modes = [
        M::Mailbox,
        M::Fifo,
        M::FifoRelaxed,
        M::Immediate,
        M::AutoVsync,
        M::AutoNoVsync,
    ];
    for mode in modes {
        let nom = crate::present::gpu::succession::nom_court(mode);
        assert!(liste.contains(&format!("\"{nom}\"")), "{nom} : {liste}");
    }
}

/// **🐞 165 — l'épisode dit le retard de la main** : la chronique porte à la boîte noire depuis
/// quand chaque image était demandée quand elle a commencé ; l'épisode en garde la médiane et la
/// pire. Une image que rien ne demandait n'y compte pas ; un épisode sans demande n'en dit rien.
#[test]
fn test_165_l_episode_dit_le_retard_de_la_main() {
    let session = |retards: &[Option<u32>]| {
        let d = Dossier::nouveau("retard-main");
        let mut c = crate::chronique::Chronique::nouvelle();
        c.boite = Some(BoiteNoire::ouvrir(&d).expect("ouverte").0);
        for &retard in retards {
            c.retard_de_l_image = retard;
            c.enregistrer(crate::chronique::Instantane {
                duree_us: 5_000,
                ..Default::default()
            });
        }
        episodes(c.boite.take().expect("la boîte"))
    };
    let e = session(&[Some(4_000), Some(6_000), None, Some(16_000)]);
    // La médiane au grain de l'histogramme, comme chaque centile de la boîte noire.
    let mut h = crate::chronique::Histogramme::nouveau();
    for us in [4_000, 6_000, 16_000] {
        h.ajouter(us);
    }
    assert_eq!(
        e[0].entier("retard_main_median_us"),
        Some(i64::from(h.centile(0.5)))
    );
    assert_eq!(e[0].entier("retard_main_pire_us"), Some(16_000));
    let e = session(&[None, None]);
    assert_eq!(
        e[0].entier("retard_main_median_us"),
        None,
        "rien ne l'attendait"
    );
}

/// **🐞 185 — l'épisode compte à part les images qui suivent une frappe**, de la touche à la fin de l'image (🐞 431) : leur nombre, leur
/// médiane, leur pire, et le plus long texte trouvé. Les images du curseur qui clignote, plus
/// lentes ici exprès, n'y entrent jamais ; un épisode sans frappe n'en dit rien.
#[test]
fn test_185_l_episode_compte_la_frappe_a_part_du_curseur() {
    let session = |images: &[(u32, Option<(u64, u64)>)]| {
        let d = Dossier::nouveau("frappe");
        let mut c = crate::chronique::Chronique::nouvelle();
        c.boite = Some(BoiteNoire::ouvrir(&d).expect("ouverte").0);
        for &(duree_us, frappe) in images {
            if let Some((touche_us, caracteres)) = frappe {
                c.frappe_de_l_image = Some(crate::chronique::FrappeDue {
                    caracteres,
                    touches_us: 0,
                });
                c.la_touche_a_pris(std::time::Duration::from_micros(touche_us));
            }
            c.enregistrer(crate::chronique::Instantane {
                duree_us,
                ..Default::default()
            });
        }
        episodes(c.boite.take().expect("la boîte"))
    };
    let clignote = (30_000, None);
    let e = session(&[
        (3_000, Some((1_000, 120))),
        clignote,
        (1_000, Some((5_000, 90))),
        clignote,
        clignote,
    ]);
    assert_eq!(e[0].entier("images"), Some(5));
    assert_eq!(
        e[0].entier("frappes"),
        Some(2),
        "le curseur n'est pas une frappe"
    );
    assert_eq!(e[0].entier("frappe_pire_us"), Some(6_000));
    let mut h = crate::chronique::Histogramme::nouveau();
    for us in [4_000, 6_000] {
        h.ajouter(us);
    }
    assert_eq!(
        e[0].entier("frappe_median_us"),
        Some(i64::from(h.centile(0.5)))
    );
    assert_eq!(
        e[0].entier("frappe_p99_us"),
        Some(i64::from(h.centile(0.99)))
    );
    assert_eq!(e[0].entier("caracteres_max"), Some(120));
    let e = session(&[clignote, clignote]);
    assert_eq!(e[0].entier("frappes"), None, "aucune frappe");
}

/// Les postes que dit une session d'une image de ces durées, sous cette carte.
fn postes_dits(nom: &str, presentation: Option<&'static str>, us: &[u32]) -> Vec<String> {
    let d = Dossier::nouveau(nom);
    let (mut b, _) = BoiteNoire::ouvrir(&d).expect("ouverte");
    b.carte(carte(presentation));
    let noms: &[&str] = &["acquerir", "textures", "present"];
    b.image(Geste::DeplacerLaVue, us.iter().sum(), (noms, us));
    let chemin = b.chemin().to_path_buf();
    b.clore();
    (std::fs::read_to_string(chemin).expect("lisible").lines())
        .filter_map(|l| json::lire(l).ok())
        .filter(|v| v.texte("type") == Some("poste"))
        .filter_map(|v| v.texte("nom").map(str::to_string))
        .collect()
}

/// **Attendre l'écran n'est pas être lent** (fiche 593) : une image de 16,7 ms qui n'en travaille que six n'explique rien ;
/// lente pour de bon, elle nomme ce qui a travaillé, jamais l'attente. Sans chaîne d'images, rendre est un travail.
#[test]
fn postes_593_l_attente_de_l_ecran_n_explique_rien() {
    let ordinaire = [3_000, 6_000, 7_700];
    assert!(postes_dits("postes-fifo", Some("fifo"), &ordinaire).is_empty());
    let lente = [3_000, 14_000, 20_000];
    assert_eq!(
        postes_dits("postes-lents", Some("fifo"), &lente),
        ["textures"]
    );
    assert_eq!(postes_dits("postes-sans", None, &ordinaire), ["present"]);
}
