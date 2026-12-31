//! Le panneau « Partager » de l'interface neuve : il dit vrai, et rien ne s'ouvre avant son bouton.

use super::*;
use crate::app::collaborer::{Entree, Pair};
use crate::salle::lien;
use crate::ui::neuve::panneau::placer;
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::Suite;
use glucose_core::salle::code::Code;

fn neuve() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.basculer_l_interface();
    app
}

/// Partagé sous ce code, sa salle connue ; `la` : ceux qui y sont.
fn partage(code: Code, la: &[&str]) -> GlucoseApp {
    let mut app = neuve();
    let qui = app.qui_je_suis("a11".into());
    let objets = std::sync::Arc::clone(&app.disque.objets);
    let (lien, _) = lien::d_epreuve();
    let mut cp = CanevasPartage::neuf(lien, code, qui, Entree::Revient, objets);
    cp.salle = "a11-1".into();
    for (i, nom) in la.iter().enumerate() {
        let pair = Pair {
            nom: nom.to_string(),
            couleur: i as u8,
            curseur: None,
            regard: None,
            vu: std::time::Instant::now(),
            lecture: Default::default(),
        };
        cp.pairs.insert(format!("p{i}"), pair);
    }
    app.lancement.agents.partage = Some(cp);
    app
}

fn mots(dit: &Dit) -> Vec<&str> {
    let lignes = dit.groupes.iter().flat_map(|g| &g.lignes);
    lignes.map(|l| l.mot.as_str()).collect()
}

#[test]
fn partager_708_seul_il_dit_que_personne_ne_le_voit() {
    let mut app = neuve();
    app.ouvrir_partager();
    let dit = app.dire_le_partage();
    assert_eq!(dit.titre, "Personne d'autre ne le voit");
    assert_eq!(
        mots(&dit),
        ["Écrire à plusieurs", "Montrer", "Une IA", "Un fichier"]
    );
    // Il se pose, et tient dans l'écran.
    for ecran in [(1_440.0, 900.0), (684.0, 600.0)] {
        let p = placer(&app.store, &app.ui, app.ui.onglets.menu.as_ref(), ecran);
        let (x, y, w, h) = p.expect("le panneau").boite;
        assert!(
            x >= 0.0 && x + w <= ecran.0 && y + h <= ecran.1,
            "{ecran:?}"
        );
    }
}

/// **Toucher « Écrire à plusieurs » n'ouvre aucune salle** : une phrase, un bouton, puis seulement la salle.
#[test]
fn partager_708_rien_ne_s_ouvre_avant_son_bouton() {
    for invitation in [Invitation::Ecrire, Invitation::Montrer] {
        let mut app = neuve();
        app.ouvrir_un_panneau(|_| MenuDesOnglets::Inviter(invitation));
        assert!(app.lancement.agents.partage.is_none());
        assert!(app.ui.question.is_none());
        let dit = app.dire_l_invitation(invitation);
        let actions: Vec<_> = dit.groupes[0].lignes.iter().map(|l| l.action).collect();
        assert_eq!(actions, [MenuAction::Partage(PARTAGER)]);
    }
}

#[test]
fn partager_708_partage_il_dit_qui_est_la() {
    let administre = || Code::neuf_administre([7; 32]);
    for (la, titre) in [
        (&[][..], "Partagé ; personne d'autre n'est là"),
        (&["Léa"][..], "Léa est là, avec toi"),
        (&["Léa", "Mamie"][..], "Léa et Mamie sont là, avec toi"),
    ] {
        assert_eq!(partage(administre(), la).dire_le_partage().titre, titre);
    }
    let dit = partage(administre(), &["Léa"]).dire_le_partage();
    let codes = [
        "Le code pour écrire",
        "Le code pour regarder",
        "Changer les codes",
    ];
    assert_eq!(mots(&dit), [&codes[..], &["Une IA", "Un fichier"]].concat());
}

/// Qui ne fait que regarder ne se voit offrir aucun code pour écrire.
#[test]
fn partager_708_un_lecteur_ne_donne_pas_ce_qu_il_n_a_pas() {
    let regarde = Code::lire_le_texte(&Code::neuf([7; 32]).texte_lire()).expect("un code");
    let dit = partage(regarde, &[]).dire_le_partage();
    let mots = mots(&dit);
    assert!(!mots.contains(&"Le code pour écrire") && !mots.contains(&"Changer les codes"));
}

/// Copier un code laisse le panneau ouvert, et il le dit ; le rouvrir plus tard ne le redit pas.
#[test]
fn partager_708_copier_se_dit_dans_le_panneau() {
    let mut app = partage(Code::neuf_administre([7; 32]), &[]);
    app.repondre_au_panneau(COPIER_LIRE);
    assert_eq!(app.ui.onglets.menu, Some(MenuDesOnglets::Partager));
    let phrase = app.dire_le_partage().phrase;
    assert!(
        phrase.starts_with("Code copié") || phrase.starts_with("Le code n'a pas pu"),
        "{phrase}"
    );
    assert!(
        !matches!(app.ui.question, Some((_, Suite::Collaborer))),
        "sans autre fenêtre"
    );
}

/// **Aucune phrase ne se coupe**, même sur un téléphone de 360 points : une phrase coupée ne dit plus rien.
#[test]
fn partager_708_chaque_phrase_se_lit_en_entier() {
    let mut app = neuve();
    let typo = crate::typography::Typography::new();
    let administre = partage(Code::neuf_administre([7; 32]), &["Léa"]);
    let tableau = app.store.project.active_board_id.clone();
    app.ouvrir_un_panneau(|_| MenuDesOnglets::Document(tableau.clone()));
    let menu = app.ui.onglets.menu.clone();
    let du_nom = placer(&app.store, &app.ui, menu.as_ref(), (1_440.0, 900.0)).expect("le nom");
    let mut groupes = du_nom.groupes;
    for dit in [
        app.dire_le_partage(),
        administre.dire_le_partage(),
        app.dire_l_invitation(Invitation::Ecrire),
        app.dire_l_invitation(Invitation::Montrer),
    ] {
        groupes.extend(dit.groupes);
    }
    for l in groupes.iter().flat_map(|g| &g.lignes) {
        let large = typo
            .measure_text(&l.phrase, 12.5, crate::typography::Face::Regular)
            .0;
        assert!(
            large <= 360.0 - 2.0 * 22.0 - 38.0,
            "« {} » : {large} points",
            l.phrase
        );
    }
}
