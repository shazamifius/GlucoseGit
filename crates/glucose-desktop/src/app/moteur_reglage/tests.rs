//! Le bouton du moteur : quand il se montre, et ce qu'il dit.

use super::*;
use crate::boite_noire::enregistrement::Carte;
use crate::ui::question::Suite;

/// Une présentation qui dit son moteur, et ne présente rien.
struct Par(&'static str);
impl crate::present::Presenter for Par {
    fn resize(
        &mut self,
        _: std::num::NonZeroU32,
        _: std::num::NonZeroU32,
    ) -> crate::error::DesktopResult<()> {
        Ok(())
    }
    fn present(
        &mut self,
        _: &tiny_skia::Pixmap,
    ) -> crate::error::DesktopResult<crate::present::Issue> {
        Ok(crate::present::Issue::Presentee)
    }
    fn nom(&self) -> &'static str {
        "témoin"
    }
    fn carte(&self) -> Option<(String, Carte)> {
        let carte = Carte {
            moteur: self.0,
            genre: "integree",
            fabricant: 0x1010,
            modele: 1,
            plafond: 8192,
            presentation: None,
            pilote: None,
        };
        Some(("témoin".into(), carte))
    }
}

fn essai() -> Choix {
    Choix::Essai(OPENGL.to_string())
}

#[test]
fn moteur_366_on_essaie_opengl_puis_on_le_garde_ou_on_en_revient() {
    let tous = ["vulkan", OPENGL];
    assert_eq!(boutons("vulkan", &Choix::Aucun, &tous, true), [ESSAYER]);
    assert_eq!(boutons(OPENGL, &essai(), &tous, true), [GARDER, REVENIR]);
    let garde = Choix::Garde(OPENGL.to_string());
    assert_eq!(boutons(OPENGL, &garde, &tous, true), [REVENIR]);
    // Promis pour l'ouverture suivante : on peut encore s'en défaire.
    let promis = Choix::Promis(OPENGL.to_string());
    assert_eq!(boutons("vulkan", &promis, &tous, true), [REVENIR]);
}

/// Sous Windows, cette fenêtre ne change pas de moteur : revenir d'un OpenGL gardé en refait un essai, que l'ouverture suivante oublie.
#[test]
fn moteur_366_ou_la_fenetre_ne_change_pas_revenir_se_dit() {
    let tous = ["vulkan", OPENGL];
    let garde = Choix::Garde(OPENGL.to_string());
    assert_eq!(boutons(OPENGL, &garde, &tous, false), [REVENIR]);
    let rendu = au_retour(true, false);
    assert!(phrase(OPENGL, &rendu).contains("comme avant à sa prochaine ouverture"));
    assert_eq!(boutons(OPENGL, &rendu, &tous, false), [GARDER], "déjà fait");
    assert_eq!(
        au_retour(false, false),
        Choix::Aucun,
        "une promesse défaite"
    );
    assert_eq!(au_retour(true, true), Choix::Aucun);
}

/// Un bouton n'est là que s'il fait quelque chose.
#[test]
fn moteur_366_rien_a_proposer_sans_autre_moteur() {
    let rien: [Reponse; 0] = [];
    let aucun = Choix::Aucun;
    assert_eq!(
        boutons("metal", &aucun, &["metal"], true),
        rien,
        "pas d'OpenGL"
    );
    let deux = ["vulkan", "dx12"];
    assert_eq!(boutons("vulkan", &aucun, &deux, true), rien, "écarté ici");
    // Gardé du temps où l'appareil avait mieux : seul, il n'y a rien où revenir.
    let garde = Choix::Garde(OPENGL.to_string());
    assert_eq!(boutons(OPENGL, &garde, &[OPENGL], true), rien, "seul");
    // Vulkan n'a pas voulu s'ouvrir : y revenir ne changerait rien.
    assert_eq!(boutons(OPENGL, &aucun, &["vulkan", OPENGL], true), rien);
}

/// La fenêtre dit qu'un essai ne dure pas, et ce qu'il faut toucher pour qu'il dure.
#[test]
fn moteur_366_la_phrase_dit_que_l_essai_ne_dure_pas() {
    let p = phrase(OPENGL, &essai());
    assert!(p.contains("OpenGL, à l'essai") && p.contains("comme avant à sa prochaine ouverture"));
    assert!(!phrase(OPENGL, &Choix::Garde(OPENGL.into())).contains("essai"));
}

/// La fenêtre « Réglages » dit le moteur et offre l'autre ; sans carte graphique, elle n'en parle pas.
#[test]
fn moteur_366_sa_ligne_dans_les_reglages() {
    let dossier = crate::epreuve::Dossier::nouveau("moteur-366");
    let mut app = GlucoseApp::new();
    app.lancement.reglages = dossier.to_path_buf();
    let lire = |app: &mut GlucoseApp| {
        app.montrer_les_reglages();
        let Some((q, Suite::Reglages)) = &app.ui.question else {
            panic!("la fenêtre des réglages");
        };
        let bouton = q.choix.iter().find(|(_, r)| *r == ESSAYER);
        (q.texte.clone(), bouton.map(|(l, _)| l.clone()))
    };
    let (texte, bouton) = lire(&mut app);
    assert!(!texte.contains("Dessin :") && bouton.is_none(), "{texte}");
    app.presenter = Some(Box::new(Par("vulkan")));
    let offert = moteurs::ici().any(|(_, m)| m == OPENGL) && moteurs::ici().count() > 1;
    let (texte, bouton) = lire(&mut app);
    assert_eq!(texte.contains("Dessin : par Vulkan."), offert, "{texte}");
    assert_eq!(bouton.as_deref(), offert.then_some("Dessiner par OpenGL"));
}

/// **Rien de tapé ne se perd si le pilote ferme Glucose** : avant de changer, tout est sur le disque, saisie ouverte comprise.
#[test]
fn moteur_366_le_texte_en_cours_est_a_l_abri_avant_de_changer() {
    use crate::interactions::text_edit::keys::Command;
    use crate::persist::disque::tests::{application, dossier, noter};
    let d = dossier("moteur-366-frappe");
    let mut app = application(&d);
    noter(&mut app, "c1", "avant");
    app.save_to(d.join("notes.glucose"));
    app.start_text_edit("c1".into(), "avant".into());
    app.apply_text_command(Command::Insert(", et la suite".into()), false);
    app.changer_la_presentation();
    // Le processus meurt ici : rien ne se ferme, rien ne se valide.
    let gardee = std::fs::read_dir(d.join("brouillons"))
        .into_iter()
        .flatten()
        .flatten()
        .find(|e| e.path().extension().is_some_and(|x| x == "saisie"))
        .and_then(|e| std::fs::read(e.path()).ok());
    let gardee = gardee.expect("la saisie est sur le disque, sans attendre une image");
    assert!(String::from_utf8_lossy(&gardee).contains("avant, et la suite"));
}
