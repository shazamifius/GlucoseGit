use super::*;
use crate::epreuve::Dossier;

const VERSION: &str = "2.0.3-beta.7";

#[test]
fn test_moteur_1_sans_fichier_tout_est_permis() {
    let l = Echelle::lire("", VERSION);
    assert!(l.echelle.permet("vulkan"));
    assert_eq!(l.vient_de_tomber, None);
    assert!(l.a_sonder.is_empty());
}

#[test]
fn test_moteur_1_un_nom_encore_ecrit_fait_tomber_ce_moteur() {
    let l = Echelle::lire("version=2.0.3-beta.7\nouverture=vulkan\n", VERSION);
    assert_eq!(l.vient_de_tomber.as_deref(), Some("vulkan"));
    assert!(!l.echelle.permet("vulkan"));
    assert!(l.echelle.permet("dx12"));
    assert!(
        l.a_sonder.is_empty(),
        "la même version ne repose pas la question"
    );
    assert!(
        !l.echelle.texte().contains("ouverture="),
        "la chute n'est dite qu'une fois"
    );
}

#[test]
fn test_moteur_1_une_session_survivante_ne_fait_tomber_personne() {
    let l = Echelle::lire("version=2.0.3-beta.7\n", VERSION);
    assert_eq!(l.vient_de_tomber, None);
    assert!(l.echelle.permet("vulkan"));
}

#[test]
fn test_moteur_1_l_echelle_descend_barreau_par_barreau() {
    let a = Echelle::lire(
        "version=2.0.3-beta.7\ntombe=vulkan\nouverture=dx12\n",
        VERSION,
    );
    assert!(
        !a.echelle.permet("vulkan"),
        "le barreau d'avant reste écarté"
    );
    assert!(!a.echelle.permet("dx12"));
    assert!(a.echelle.permet("gl"));
}

#[test]
fn test_moteur_1_une_nouvelle_version_sonde_sans_rouvrir() {
    let l = Echelle::lire("version=2.0.3-beta.6\ntombe=vulkan\n", VERSION);
    assert_eq!(l.a_sonder, ["vulkan"]);
    assert!(
        !l.echelle.permet("vulkan"),
        "tant que la sonde n'a pas survécu, ce lancement ne l'ouvre pas"
    );
    assert!(l.echelle.texte().starts_with("version=2.0.3-beta.7\n"));
}

#[test]
fn test_moteur_1_la_sonde_qui_survit_rend_le_moteur() {
    let mut l = Echelle::lire("version=2.0.3-beta.6\ntombe=vulkan\n", VERSION).echelle;
    l.oublier("vulkan");
    assert!(l.permet("vulkan"));
    assert!(!l.texte().contains("tombe="));
}

#[test]
fn test_moteur_1_un_fichier_illisible_n_est_pas_un_souvenir() {
    let l = Echelle::lire("\u{0}n'importe quoi\n=\ntombe=\n", VERSION);
    assert!(l.echelle.permet(""));
    assert_eq!(l.vient_de_tomber, None);
}

#[test]
fn test_moteur_1_ce_qui_est_ecrit_survit_a_l_ouverture_et_s_efface_a_la_premiere_image() {
    let dossier = Dossier::nouveau("echelle");
    let (mut ici, tombe, _) = Habitee::ouvrir(&dossier, VERSION);
    assert_eq!(tombe, None);
    ici.j_ouvre("vulkan");
    let (_, tombe, _) = Habitee::ouvrir(&dossier, VERSION);
    assert_eq!(
        tombe.map(|t| (t.moteur, t.choisi)),
        Some(("vulkan".to_string(), false)),
        "aucune première image : il est tombé"
    );

    let dossier = Dossier::nouveau("echelle-survit");
    let (mut ici, _, _) = Habitee::ouvrir(&dossier, VERSION);
    ici.j_ouvre("vulkan");
    ici.survecu();
    let (suivant, tombe, _) = Habitee::ouvrir(&dossier, VERSION);
    assert_eq!(tombe, None, "la première image a effacé le nom");
    assert!(suivant.echelle.permet("vulkan"));
}

#[test]
fn test_moteur_1_les_epreuves_n_ont_aucune_echelle() {
    // `ICI` n'est posé que par le vrai lancement : tous les moteurs restent permis, et rien
    // ne s'écrit chez la personne qui lance les épreuves.
    assert!(ICI.get().is_none());
    assert_eq!(barreaux().len(), moteurs::ici().count());
}

/// **L'ordre dans le code est toute la garantie** : le nom s'écrit avant que le pilote se charge,
/// et aucune épreuve sans fenêtre ne peut ouvrir ce chemin.
#[test]
fn test_moteur_1_le_nom_s_ecrit_avant_l_instance() {
    let source = include_str!("../gpu/ouverture.rs");
    let ecrit = source
        .find("echelle::j_ouvre(nom)")
        .expect("le nom s'écrit");
    let instance = source
        .find("moteurs::instance_pour_la_fenetre(")
        .expect("l'instance");
    assert!(
        ecrit < instance,
        "le nom doit s'écrire avant d'atteindre le pilote"
    );
    assert!(
        source.contains("echelle::barreaux()"),
        "et l'échelle choisit les moteurs"
    );
}

#[test]
fn test_moteur_1_une_image_presentee_et_une_fin_propre_effacent_le_nom() {
    let presentation = include_str!("../../app/presentation.rs");
    assert!(presentation.contains("echelle::survecu()"));
    let fin = include_str!("../../app/fin.rs");
    assert!(fin.contains("echelle::fermer()"));
    let demarrage = include_str!("../../demarrage.rs");
    assert!(demarrage.contains("echelle::habiter("));
}

/// **Un vrai plantage** : ce processus d'épreuve meurt à l'ouverture, et le suivant le sait.
#[test]
fn test_moteur_1_un_processus_mort_a_l_ouverture_fait_tomber_le_moteur() {
    let dossier = Dossier::nouveau("echelle-plantage");
    let statut = std::process::Command::new(std::env::current_exe().expect("l'épreuve"))
        .args(["--exact", "present::echelle::tests::tomber_ici"])
        .args(["--ignored", "--test-threads=1", "--nocapture"])
        .env(TOMBER, "vulkan")
        .env("GLUCOSE_ECHELLE_D_EPREUVE", &*dossier)
        .stderr(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .status()
        .expect("le processus qui va tomber");
    assert!(!statut.success(), "il devait tomber");
    let (suivant, tombe, _) = Habitee::ouvrir(&dossier, VERSION);
    assert_eq!(tombe.map(|t| t.moteur).as_deref(), Some("vulkan"));
    assert!(!suivant.echelle.permet("vulkan"));
}

#[test]
#[ignore = "lancé par test_moteur_1_un_processus_mort_a_l_ouverture_fait_tomber_le_moteur"]
fn tomber_ici() {
    let Some(dossier) = std::env::var_os("GLUCOSE_ECHELLE_D_EPREUVE") else {
        return;
    };
    let (mut ici, _, _) = Habitee::ouvrir(Path::new(&dossier), VERSION);
    ici.j_ouvre("vulkan");
    tomber_si_demande("vulkan");
}

/// Les moteurs dans l'ordre où cette échelle les essaierait.
fn ordre(e: &Habitee) -> Vec<&'static str> {
    let tous = [((), "vulkan"), ((), "dx12"), ((), "gl")];
    let rangee = e.echelle.ranger(tous.into_iter());
    rangee.into_iter().map(|m| m.1).collect()
}

fn gl(choix: fn(String) -> Choix) -> Choix {
    choix("gl".to_string())
}

fn rouvrir(d: &Dossier) -> (Habitee, Option<Tombe>) {
    let (ici, tombe, _) = Habitee::ouvrir(d, VERSION);
    (ici, tombe)
}

/// **Un essai que rien n'a gardé ne dure pas** : l'écran noir que personne ne peut quitter se quitte en rouvrant Glucose.
#[test]
fn moteur_366_un_essai_sans_garder_s_oublie_a_l_ouverture_suivante() {
    let d = Dossier::nouveau("moteur-366-essai");
    let (mut ici, _) = rouvrir(&d);
    assert_eq!(ordre(&ici), ["vulkan", "dx12", "gl"]);
    ici.choisir(gl(Choix::Essai));
    assert_eq!(ordre(&ici), ["gl", "vulkan", "dx12"]);
    ici.j_ouvre("gl");
    ici.survecu(); // Des images partent : Glucose ne peut pas savoir si on les voit.
    let (ici, tombe) = rouvrir(&d);
    assert_eq!(ordre(&ici), ["vulkan", "dx12", "gl"]);
    assert_eq!(tombe, None);
}

#[test]
fn moteur_366_garde_il_passe_devant_a_chaque_ouverture() {
    let d = Dossier::nouveau("moteur-366-garde");
    let (mut ici, _) = rouvrir(&d);
    ici.choisir(gl(Choix::Essai));
    ici.garder();
    drop(ici);
    let (ici, _, _) = Habitee::ouvrir(&d, "2.0.4");
    assert_eq!(ordre(&ici), ["gl", "vulkan", "dx12"], "une version neuve");
    let (mut ici, _) = rouvrir(&d);
    ici.choisir(Choix::Aucun);
    assert_eq!(ordre(&rouvrir(&d).0), ["vulkan", "dx12", "gl"]);
}

/// Sous Windows, l'essai attend l'ouverture suivante : une promesse, tenue une fois.
#[test]
fn moteur_366_une_promesse_se_tient_une_seule_fois() {
    let d = Dossier::nouveau("moteur-366-promis");
    let (mut ici, _) = rouvrir(&d);
    ici.choisir(gl(Choix::Promis));
    assert_eq!(ordre(&ici)[0], "vulkan", "pas encore");
    assert_eq!(ordre(&rouvrir(&d).0)[0], "gl", "l'ouverture suivante");
    assert_eq!(ordre(&rouvrir(&d).0)[0], "vulkan", "celle d'après");
}

/// **Aucune image par le moteur choisi** : l'ouverture suivante s'en passe et le dit, que Glucose soit tombé ou qu'on l'ait fermé.
#[test]
fn moteur_366_sans_premiere_image_l_ouverture_suivante_revient_et_le_dit() {
    for ferme in [false, true] {
        for choix in [Choix::Essai, Choix::Garde] {
            let d = Dossier::nouveau("moteur-366-muet");
            let (mut ici, _) = rouvrir(&d);
            ici.choisir(gl(choix));
            ici.j_ouvre("gl");
            if ferme {
                ici.fermer();
            }
            let (ici, tombe) = rouvrir(&d);
            let tombe = tombe.expect("cela se dit");
            assert!(tombe.choisi && tombe.moteur == "gl");
            assert_eq!(ordre(&ici), ["vulkan", "dx12"], "fermé : {ferme}");
            drop(ici);
            let (ici, tombe) = rouvrir(&d);
            assert_eq!((ordre(&ici), tombe), (vec!["vulkan", "dx12"], None));
        }
    }
}

/// L'ordre de Glucose, lui, n'est pour rien dans une fenêtre fermée trop vite.
#[test]
fn moteur_366_fermer_avant_la_premiere_image_n_ecarte_pas_vulkan() {
    let d = Dossier::nouveau("moteur-366-vite");
    let (mut ici, _) = rouvrir(&d);
    ici.j_ouvre("vulkan");
    ici.fermer();
    let (ici, tombe) = rouvrir(&d);
    assert_eq!((ordre(&ici)[0], tombe), ("vulkan", None));
}

/// OpenGL refusé ici : il ne se propose plus, et une version neuve reposera la question.
#[test]
fn moteur_366_un_moteur_ecarte_ne_se_propose_plus() {
    let d = Dossier::nouveau("moteur-366-ecarte");
    let (mut ici, _) = rouvrir(&d);
    ici.choisir(gl(Choix::Essai));
    ici.echelle.ecarter("gl");
    ici.retenir();
    assert_eq!(ici.echelle.choix, Choix::Aucun);
    assert!(!rouvrir(&d).0.echelle.permet("gl"));
    let (_, _, a_sonder) = Habitee::ouvrir(&d, "2.0.4");
    assert_eq!(a_sonder, ["gl"]);
}
