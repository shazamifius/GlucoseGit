//! Le panneau « Partager » de l'interface neuve : il dit vrai, et rien ne s'ouvre avant son bouton.

use super::*;
use crate::app::collaborer::COPIER_ADMIN;
use crate::app::collaborer::{Entree, Pair};
use crate::salle::lien::{
    self,
    appareils::{Appareil, Liste},
    Ordre,
};
use crate::ui::neuve::panneau::placer;
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::{Famille, Suite};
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
    cp.qui_entre.sait_effacer = true;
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

/// Un appareil de la liste que tient la salle.
fn appareil(nom: &str, grade: &str, en_ligne: bool, vu: u64) -> Appareil {
    Appareil {
        id: format!("{nom}-{grade}-{vu}"),
        grade: grade.into(),
        vu,
        banni: false,
        en_ligne,
        ia: 0,
        nom: Some(nom.into()),
    }
}

/// Administré d'ici, la salle ayant dit cette liste ; le premier appareil est toujours celui d'ici.
fn administre(autres: Vec<Appareil>) -> GlucoseApp {
    let mut app = partage(Code::neuf_administre([7; 32]), &[]);
    let cp = app.lancement.agents.partage.as_mut().expect("partagé");
    let ici = appareil(&cp.qui.nom, "admin", true, 9);
    cp.qui_entre.liste = Some(Liste {
        nouveaux: true,
        appareils: [vec![ici], autres].concat(),
        ..Default::default()
    });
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
    let pour_moi = MenuAction::Inviter(Invitation::MonAppareil);
    for (invitation, attendus) in [
        (
            Invitation::Ecrire,
            &[MenuAction::Partage(PARTAGER), pour_moi][..],
        ),
        (
            Invitation::Montrer,
            &[MenuAction::Partage(PARTAGER_LIRE)][..],
        ),
        (
            Invitation::MonAppareil,
            &[
                MenuAction::Partage(PARTAGER_ADMIN),
                MenuAction::Inviter(Invitation::Ecrire),
            ][..],
        ),
    ] {
        let mut app = neuve();
        app.ouvrir_un_panneau(|_| MenuDesOnglets::Inviter(invitation));
        assert!(app.lancement.agents.partage.is_none());
        assert!(app.ui.question.is_none());
        let dit = app.dire_l_invitation(invitation);
        let actions: Vec<_> = dit.groupes[0].lignes.iter().map(|l| l.action).collect();
        assert_eq!(actions, attendus);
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
        "Une IA",
        "Un fichier",
        "Arrêter de partager",
    ];
    assert_eq!(mots(&dit), codes);
    assert_eq!(dit.pied[0].1, "Changer les codes");
}

/// Qui ne fait que regarder ne se voit offrir aucun code pour écrire.
#[test]
fn partager_708_un_lecteur_ne_donne_pas_ce_qu_il_n_a_pas() {
    let regarde = Code::lire_le_texte(&Code::neuf([7; 32]).texte_lire()).expect("un code");
    let dit = partage(regarde, &[]).dire_le_partage();
    assert!(!dit.pied.iter().any(|(_, m)| *m == "Changer les codes"));
    let mots = mots(&dit);
    assert!(!mots.contains(&"Le code pour écrire") && !mots.contains(&"Arrêter de partager"));
    assert_eq!(mots.last(), Some(&"Quitter le partage"));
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
    let partagee = partage(Code::neuf_administre([7; 32]), &["Léa"]);
    let mut gens = administre((0..5).map(|n| appareil("Léa", "ecrit", true, n)).collect());
    let mut ferme = administre(vec![appareil("Léa", "lit", false, 0)]);
    let cp = ferme.lancement.agents.partage.as_mut().expect("partagé");
    cp.qui_entre.liste.as_mut().expect("la liste").nouveaux = false;
    gens.lancement
        .agents
        .partage
        .as_mut()
        .expect("partagé")
        .salle = "a11-1".into();
    let invite = partage(Code::neuf([7; 32]), &[]);
    let tableau = app.store.project.active_board_id.clone();
    app.ouvrir_un_panneau(|_| MenuDesOnglets::Document(tableau.clone()));
    let menu = app.ui.onglets.menu.clone();
    let du_nom = placer(&app.store, &app.ui, menu.as_ref(), (1_440.0, 900.0)).expect("le nom");
    let mut groupes = du_nom.groupes;
    for dit in [
        app.dire_le_partage(),
        partagee.dire_le_partage(),
        gens.dire_le_partage(),
        ferme.dire_le_partage(),
        invite.dire_le_partage(),
        app.dire_l_invitation(Invitation::Ecrire),
        app.dire_l_invitation(Invitation::Montrer),
        app.dire_l_invitation(Invitation::MonAppareil),
    ] {
        groupes.extend(dit.groupes);
    }
    for g in &groupes {
        let large = typo.measure_text(g.nom, 12.5, crate::typography::Face::Regular);
        assert!(large.0 <= 360.0 - 2.0 * 22.0, "« {} » : {}", g.nom, large.0);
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

/// **Le code qui peut tout le dit avant d'exister**, et de là on revient à celui qu'on donne.
#[test]
fn partager_737_le_code_qui_peut_tout_le_dit_d_abord() {
    let mut app = neuve();
    app.ouvrir_un_panneau(|_| MenuDesOnglets::Inviter(Invitation::MonAppareil));
    assert!(app.lancement.agents.partage.is_none());
    let dit = app.dire_l_invitation(Invitation::MonAppareil);
    assert_eq!(dit.phrase, "Ce code peut tout, même arrêter le partage.");
    assert!(dit.groupes[0].lignes[0]
        .phrase
        .starts_with("Ne le donne à personne"));

    // Au téléphone, la ligne qui mène ici et celle qui crée le code ne sont pas sous le même doigt.
    if let Some(n) = &mut app.ui.neuve {
        n.etroite = true;
    }
    let sous_le_doigt = |app: &mut GlucoseApp, i| {
        app.ouvrir_un_panneau(|_| MenuDesOnglets::Inviter(i));
        let menu = app.ui.onglets.menu.clone();
        let p = placer(&app.store, &app.ui, menu.as_ref(), (400.0, 860.0)).expect("le panneau");
        (0..860)
            .map(|y| crate::ui::neuve::panneau::sous(&p, (200.0, y as f32)).flatten())
            .collect::<Vec<_>>()
    };
    let avant = sous_le_doigt(&mut app, Invitation::Ecrire);
    let apres = sous_le_doigt(&mut app, Invitation::MonAppareil);
    let mene = Some(MenuAction::Inviter(Invitation::MonAppareil));
    let cree = Some(MenuAction::Partage(PARTAGER_ADMIN));
    assert!(avant.contains(&mene) && apres.contains(&cree));
    let mut deux_fois = avant.iter().zip(&apres);
    assert!(!deux_fois.any(|(a, b)| *a == mene && *b == cree));
}

/// Une heure que la salle ne connaît pas ne se dit pas ; ce qu'il peut faire, si.
#[test]
fn partager_737_sans_heure_la_ligne_dit_le_reste() {
    let app = administre(vec![appareil("Mamie", "lit", false, 0)]);
    let dit = app.dire_le_partage();
    assert_eq!(dit.groupes[0].lignes[0].phrase, "Regarde");
}

/// **Le titre dit qui a accès**, présent ou non ; l'appareil d'ici ne se compte pas, et le même nom ne compte qu'une fois.
#[test]
fn partager_732_le_titre_dit_qui_y_a_acces() {
    let lea = |la| appareil("Léa", "ecrit", la, 5);
    let mamie = appareil("Mamie", "lit", false, 3);
    let moi = partage(Code::neuf_administre([7; 32]), &[]);
    let moi =
        (moi.lancement.agents.partage.as_ref()).map_or(String::new(), |cp| cp.qui.nom.clone());
    for (autres, titre) in [
        (vec![], "Partagé ; personne n'est encore venu"),
        (vec![lea(false)], "Léa y a accès"),
        (vec![lea(true), lea(false)], "Léa y a accès"),
        (vec![mamie.clone(), lea(true)], "Léa et Mamie y ont accès"),
        (
            vec![lea(true), mamie.clone(), appareil("Zoé", "lit", false, 1)],
            "Léa et 2 autres y ont accès",
        ),
        (
            vec![appareil(&moi, "admin", false, 2)],
            "Toi seul, sur tes appareils",
        ),
    ] {
        assert_eq!(administre(autres).dire_le_partage().titre, titre);
    }
}

/// Chacun a sa ligne, les présents d'abord ; la toucher nomme bien celui-là. Une porte déjà fermée n'a pas accès.
#[test]
fn partager_732_toucher_quelqu_un_vise_le_bon() {
    let banni = Appareil {
        banni: true,
        ..appareil("Parti", "ecrit", false, 8)
    };
    let mut app = administre(vec![
        appareil("Mamie", "lit", false, 7),
        banni,
        appareil("Léa", "ecrit", true, 1),
    ]);
    let dit = app.dire_le_partage();
    let gens = &dit.groupes[0].lignes;
    let noms: Vec<_> = gens.iter().map(|l| l.mot.as_str()).collect();
    assert_eq!(noms, ["Léa", "Mamie"]);
    assert_eq!(gens[0].phrase, "Écrit · là, maintenant");
    let MenuAction::Partage(vers_lea) = gens[0].action else {
        panic!("une réponse");
    };
    assert_eq!(vers_lea, Reponse::De(Famille::AppareilAFermer, 3));
    app.repondre_au_panneau(vers_lea);
    let question = app.ui.question.as_ref().map(|(q, _)| q.titre.as_str());
    assert_eq!(question, Some("Fermer la porte à Léa"));
}

/// À plus de trois, une ligne dit combien d'autres : les codes gardent leur place, même sur un téléphone.
#[test]
fn partager_732_beaucoup_de_monde_laisse_la_place_des_codes() {
    let foule = (0..12).map(|n| appareil(&format!("Invité {n}"), "lit", false, n));
    let mut app = administre(foule.collect());
    app.ouvrir_partager();
    let dit = app.dire_le_partage();
    let gens: Vec<_> = dit.groupes[0]
        .lignes
        .iter()
        .map(|l| l.mot.as_str())
        .collect();
    assert_eq!(gens, ["Invité 11", "Invité 10", "Et 10 autres"]);
    let p = placer(
        &app.store,
        &app.ui,
        app.ui.onglets.menu.as_ref(),
        (400.0, 860.0),
    );
    let p = p.expect("le panneau");
    assert!(!p.serre && p.boite.1 >= 0.0, "{:?}", p.boite);
    // Couché, il manque de hauteur : ses lignes passent côte à côte, et rien ne sort de l'écran.
    if let Some(n) = &mut app.ui.neuve {
        n.etroite = true;
    }
    let couche = placer(
        &app.store,
        &app.ui,
        app.ui.onglets.menu.as_ref(),
        (850.0, 393.0),
    );
    let couche = couche.expect("le panneau");
    assert!(couche.boite.1 >= 0.0, "{:?}", couche.boite);
    let typo = &app.renderer.typography;
    let lue = crate::ui::neuve::panneau_dessin::place_de_la_phrase(&couche, typo, 1.0);
    assert!(
        lue.is_some_and(|(x, y)| x > 0.0 && y < 44.0),
        "à côté du titre"
    );
    let lignes: Vec<_> = couche
        .groupes
        .iter()
        .flat_map(|g| &g.lignes)
        .map(|l| l.boite)
        .collect();
    for (i, a) in lignes.iter().enumerate() {
        assert!(
            a.0 + a.2 <= 850.0 && a.1 + a.3 <= 393.0 && a.2 >= 200.0,
            "{a:?}"
        );
        let croise = |b: &(f32, f32, f32, f32)| {
            a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
        };
        assert!(
            !lignes[..i].iter().any(croise),
            "{a:?} en recouvre une autre"
        );
    }
}

/// **Un code qu'on donnerait pour rien ne s'offre pas** : la porte fermée aux nouveaux, la ligne qui la rouvre prend sa place.
#[test]
fn partager_732_fermee_aux_nouveaux_elle_n_offre_aucun_code() {
    let mut app = administre(vec![appareil("Léa", "ecrit", true, 1)]);
    let cp = app.lancement.agents.partage.as_mut().expect("partagé");
    cp.qui_entre.liste.as_mut().expect("la liste").nouveaux = false;
    let dit = app.dire_le_partage();
    assert!(mots(&dit).contains(&"Laisser entrer les nouveaux"));
    assert!(!mots(&dit).iter().any(|m| m.starts_with("Le code")));
}

/// **La liste se demande une fois par ouverture**, et quand quelqu'un arrive ; jamais fermé, jamais d'un invité.
#[test]
fn partager_732_la_liste_se_demande_a_l_ouverture() {
    let mut app = partage(Code::neuf_administre([7; 32]), &[]);
    let (fil, _salle, confies) = lien::a_l_ecoute();
    app.lancement.agents.partage.as_mut().expect("partagé").lien = fil;
    let demandes = || {
        confies
            .try_iter()
            .filter(|o| matches!(o, Ordre::Admin(_)))
            .count()
    };
    app.suivre_le_panneau_de_partage();
    assert_eq!(demandes(), 0, "fermé");
    app.ouvrir_partager();
    app.suivre_le_panneau_de_partage();
    assert_eq!(demandes(), 1);
    let lea = partage(Code::neuf([7; 32]), &["Léa"]);
    let pairs = lea.lancement.agents.partage.expect("partagé").pairs;
    app.lancement
        .agents
        .partage
        .as_mut()
        .expect("partagé")
        .pairs = pairs;
    app.suivre_le_panneau_de_partage();
    app.suivre_le_panneau_de_partage();
    assert_eq!(demandes(), 1, "Léa arrive");
    app.lancement.agents.partage.as_mut().expect("partagé").code = Code::neuf([7; 32]);
    app.ui.onglets.menu = None;
    app.suivre_le_panneau_de_partage();
    app.ouvrir_partager();
    assert_eq!(demandes(), 0, "un invité ne la demande pas");
}

/// **Le code promis est celui qui se copie** : « Montrer » donne celui qui regarde, sans qu'une autre fenêtre s'ouvre.
#[test]
fn partager_732_le_code_promis_est_celui_qui_se_donne() {
    for (bouton, voulu) in [
        (PARTAGER, COPIER_ECRIRE),
        (PARTAGER_LIRE, COPIER_LIRE),
        (PARTAGER_ADMIN, COPIER_ADMIN),
    ] {
        assert_eq!(donner::code_voulu(bouton), voulu);
        let mut app = partage(Code::neuf_administre([7; 32]), &[]);
        let cp = app.lancement.agents.partage.as_mut().expect("partagé");
        (cp.entree, cp.a_donner) = (Entree::Partage, voulu);
        cp.salle.clear();
        app.ouvrir_partager();
        assert_eq!(
            app.dire_le_partage().phrase,
            "Le code vient dès que Glucose est relié."
        );
        assert!(!mots(&app.dire_le_partage())
            .iter()
            .any(|m| m.starts_with("Le code")));
        app.salle_a_jour(0);
        let attendu = app.copier_et_dire(voulu).expect("un code");
        let dit = match &app.ui.question {
            None => app.dire_le_partage().phrase,
            Some((q, _)) => q.texte.clone(),
        };
        assert!(
            dit.starts_with(attendu.lines().next().unwrap_or("?")),
            "{dit}"
        );
    }
}

/// **« Arrêter de partager » se voit dès « Partager »**, dit ce que les autres gardent, et revient au panneau.
#[test]
fn partager_732_arreter_part_du_panneau_et_y_revient() {
    let mut app = administre(vec![appareil("Léa", "ecrit", true, 1)]);
    let dit = app.dire_le_partage();
    let fin = dit
        .groupes
        .last()
        .and_then(|g| g.lignes.last())
        .expect("la fin");
    assert_eq!(
        (fin.mot.as_str(), fin.phrase.as_str()),
        ("Arrêter de partager", "Chacun garde ce qu'il a déjà.")
    );
    app.repondre_au_panneau(effacer::EFFACER);
    let (q, _) = app.ui.question.take().expect("il demande d'abord");
    assert!(q.texte.contains("Rien ne disparaît chez les autres"));
    assert!(app.lancement.agents.partage.is_some());
    app.repondre_a_collaborer(q.choix[q.focus].1);
    assert!(app.ui.question.is_none(), "« Retour » rend le panneau");
    assert_eq!(app.ui.onglets.menu, Some(MenuDesOnglets::Partager));
}

/// **Hors ligne, « Arrêter » se voit encore** : le cacher ferait croire qu'on ne le peut pas. Seul un relais d'avant, qui a répondu sans
/// savoir le faire, laisse la place à « Quitter ».
#[test]
fn partager_732_arreter_se_voit_hors_ligne() {
    use crate::agents::publique::lien::EtatDuLien;
    for (etat, fin) in [
        (EtatDuLien::Hors("panne".into()), "Arrêter de partager"),
        (EtatDuLien::EnRoute, "Arrêter de partager"),
        (EtatDuLien::Relie, "Quitter le partage"),
    ] {
        let mut app = partage(Code::neuf_administre([7; 32]), &[]);
        let cp = app.lancement.agents.partage.as_mut().expect("partagé");
        cp.qui_entre.sait_effacer = false;
        cp.lien.poser_l_etat(etat);
        assert_eq!(mots(&app.dire_le_partage()).last(), Some(&fin));
    }
}

/// **Une phrase que le panneau couperait se lit dans la fenêtre** : un code qui n'a pas pu se copier doit pouvoir se recopier.
#[test]
fn partager_732_une_phrase_longue_ne_se_coupe_pas() {
    let mut app = partage(Code::neuf_administre([7; 32]), &[]);
    let long = format!(
        "Le code n'a pas pu se copier ; le voici :\n{}",
        "x".repeat(60)
    );
    app.montrer_le_partage(Some(long.clone()));
    let texte = app
        .ui
        .question
        .take()
        .map(|(q, _)| q.texte)
        .unwrap_or_default();
    assert!(texte.starts_with(&long), "{texte}");
    app.montrer_le_partage(Some(
        "Le partage est arrêté. Ton document n'a pas changé.".into(),
    ));
    assert!(app.ui.question.is_none());
}

/// L'image de chaque état, pour la juger : `GLUCOSE_IMAGES=<dossier> cargo test -p glucose-desktop --lib images_732 -- --ignored`.
#[test]
#[ignore = "écrit des images"]
fn images_732() {
    let Some(dossier) = std::env::var_os("GLUCOSE_IMAGES").map(std::path::PathBuf::from) else {
        return;
    };
    let hier = crate::app::agents::a_present() * 1_000 - 86_400_000;
    let gens = || {
        vec![
            appareil("Léa", "ecrit", true, 5),
            appareil("Mamie", "lit", false, hier),
        ]
    };
    let foule = || {
        (0..7)
            .map(|n| appareil(&format!("Invité {n}"), "lit", n > 5, n))
            .collect()
    };
    let mut ferme = administre(gens());
    let cp = ferme.lancement.agents.partage.as_mut().expect("partagé");
    cp.qui_entre.liste.as_mut().expect("la liste").nouveaux = false;
    let scenes = [
        ("seul", neuve(), MenuDesOnglets::Partager),
        (
            "ecrire",
            neuve(),
            MenuDesOnglets::Inviter(Invitation::Ecrire),
        ),
        (
            "montrer",
            neuve(),
            MenuDesOnglets::Inviter(Invitation::Montrer),
        ),
        (
            "mon-appareil",
            neuve(),
            MenuDesOnglets::Inviter(Invitation::MonAppareil),
        ),
        ("personne", administre(vec![]), MenuDesOnglets::Partager),
        ("deux", administre(gens()), MenuDesOnglets::Partager),
        ("foule", administre(foule()), MenuDesOnglets::Partager),
        ("ferme", ferme, MenuDesOnglets::Partager),
        (
            "invite",
            partage(Code::neuf([7; 32]), &["Léa"]),
            MenuDesOnglets::Partager,
        ),
    ];
    for (nom, mut app, menu) in scenes {
        for (ou, l, h, etroite) in [
            ("pc", 1_100u32, 860u32, false),
            ("tel", 400, 860, true),
            ("couche", 850, 393, true),
        ] {
            if let Some(n) = &mut app.ui.neuve {
                n.etroite = etroite;
            }
            app.ouvrir_un_panneau(|_| menu.clone());
            let mut toile = tiny_skia::Pixmap::new(l, h).expect("une toile");
            let theme = crate::theme::Theme::dark();
            toile.fill(theme.bg_canvas);
            let ecran = (l as f32, h as f32);
            let p = placer(&app.store, &app.ui, app.ui.onglets.menu.as_ref(), ecran).expect("lui");
            let kit = (&app.renderer.typography, &theme);
            crate::ui::neuve::panneau_dessin::dessiner(
                &mut toile.as_mut(),
                &p,
                kit,
                ((-1.0, -1.0), 1.0),
            );
            toile
                .save_png(dossier.join(format!("{nom}-{ou}.png")))
                .expect("une image");
        }
    }
}
