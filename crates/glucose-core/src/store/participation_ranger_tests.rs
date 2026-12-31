//! 🐞 370 : un geste qui déplace des nœuds et en retire un déplace les mêmes chez les autres.

use super::retour_tests::{ferme, revenir};
use super::tests::{depart, depart_de, Salle};
use super::Envoi;
use crate::geometry::Rect;
use crate::store::journal::partage::EditionPartagee;
use crate::store::mettre_en_ordre::EnOrdre;
use crate::store::order::StackMove;
use crate::store::Store;
use crate::types::{Annotation, Board, BoardImage, CanvasFolder, Project};

const T: &str = "main";

fn places(s: &Store) -> Vec<(String, f64, f64)> {
    let b = &s.project.boards[0];
    let mut v: Vec<_> = (b.images.iter())
        .map(|i| (i.id.clone(), i.x, i.y))
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// Ce qu'Alice vient de faire arrive chez Bob : les mêmes nœuds, aux mêmes places.
fn pareils(salle: &mut Salle, alice: &mut Store, bob: &mut Store, quoi: &str) {
    salle.poster(alice);
    salle.livrer(alice);
    salle.livrer(bob);
    assert_eq!(places(alice), places(bob), "{quoi}");
}

/// **Une photo lâchée sur un dossier** : le glisser et le rangement sont un seul geste. Chez l'autre, la voisine qui avait pris
/// son rang partait à sa place.
#[test]
fn ranger_370_lachee_sur_un_dossier_sa_voisine_ne_bouge_pas() {
    let (mut salle, mut alice, mut bob) = depart();
    // Loin : un dossier qui naît prend ce qu'il recouvre.
    let mut d = CanvasFolder::new("d", "archive", "");
    d.x = 3000.0;
    alice.create_folder(T, d);
    pareils(&mut salle, &mut alice, &mut bob, "le dossier");
    let avant = places(&alice);
    alice.begin_live_edit();
    alice.select_image("a".into(), false);
    alice.move_selected(T, 400.0, 30.0);
    let range = alice.ranger_dans_un_dossier(T, "d", &["a"]);
    assert!(range.is_ok());
    alice.end_live_edit();
    assert_eq!(places(&alice)[..], avant[1..], "les autres n'ont pas bougé");
    pareils(&mut salle, &mut alice, &mut bob, "le geste");
    assert!(alice.undo());
    assert_eq!(places(&alice), avant);
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Z");
    assert!(alice.redo());
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Y");
}

/// **« Empiler » change l'ordre, puis les places** : son `Ctrl+Z` rend les places d'abord.
#[test]
fn ranger_370_empiler_se_defait_pareil_chez_l_autre() {
    let (mut salle, mut alice, mut bob) = depart();
    for (k, id) in ["d", "e"].into_iter().enumerate() {
        let x = 500.0 - 400.0 * k as f64;
        alice.add_image(T, BoardImage::new(id, x, 900.0, 100.0, 100.0));
    }
    alice.select_image("a".into(), false);
    alice.select_image("d".into(), true);
    alice.select_image("e".into(), true);
    pareils(&mut salle, &mut alice, &mut bob, "le départ");
    let avant = places(&alice);
    assert!(alice.empiler_la_selection(T) > 0);
    pareils(&mut salle, &mut alice, &mut bob, "empiler");
    assert_ne!(places(&alice), avant, "la scène exerce le cas");
    assert!(alice.undo());
    assert_eq!(places(&alice), avant);
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Z");
    assert!(alice.redo());
    pareils(&mut salle, &mut alice, &mut bob, "son Ctrl+Y");
}

/// Ce qu'une 34 envoie quand Alice lâche « a » sur le dossier : le déplacement nomme « b », qui a pris son rang.
fn abimer(salle: &mut Salle, alice: &mut Store, bob: &mut Store) {
    let mut d = CanvasFolder::new("d", "archive", "");
    d.x = 3000.0;
    alice.create_folder(T, d);
    pareils(salle, alice, bob, "le dossier");
    alice.begin_live_edit();
    alice.select_image("a".into(), false);
    alice.move_selected(T, 400.0, 30.0);
    assert!(alice.ranger_dans_un_dossier(T, "d", &["a"]).is_ok());
    alice.end_live_edit();
    salle.poster(alice);
    let Some((_, lettre)) = salle.lettres.last_mut() else {
        panic!("une lettre");
    };
    let Envoi::Geste(g) = &mut lettre.envoi else {
        panic!("un geste");
    };
    for e in &mut g.editions {
        if let EditionPartagee::Deplacement(d) = e {
            assert_eq!(d.images, ["a"]);
            d.images = vec!["b".into()];
        }
    }
    salle.livrer(alice);
    salle.livrer(bob);
    assert_ne!(places(alice), places(bob), "les deux diffèrent, en silence");
}

/// **Un canevas déjà abîmé se remet d'accord quand celui qui a fait le geste rouvre** : la salle garde le mauvais nom, son
/// fichier garde les bonnes places, et l'écart entre les deux part comme un travail fait loin d'elle. Si l'autre rouvre le
/// premier, rien ne change encore : son canevas est ce que la salle raconte.
#[test]
fn ranger_370_un_canevas_deja_abime_se_repare_en_rouvrant() {
    let (mut salle, mut alice, mut bob) = depart();
    abimer(&mut salle, &mut alice, &mut bob);
    let justes = places(&alice);
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    let _ = revenir(&salle, &mut bob, vu, "k3");
    salle.poster(&mut bob);
    assert_ne!(places(&bob), justes, "l'autre d'abord : rien");
    let mut alice = ferme(&alice);
    let revenu = revenir(&salle, &mut alice, vu, "a7");
    assert!(revenu.conflits.is_empty(), "{revenu:?}");
    pareils(&mut salle, &mut alice, &mut bob, "rouvert par elle");
    assert_eq!(places(&bob), justes);
}

/// **Si l'autre a bougé la voisine depuis, c'est sa place qui reste**, chez les deux.
#[test]
fn ranger_370_deja_abime_et_bouge_depuis_la_salle_l_emporte() {
    let (mut salle, mut alice, mut bob) = depart();
    abimer(&mut salle, &mut alice, &mut bob);
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    bob.update_image(T, "b", |i| i.x = 77.0);
    salle.poster(&mut bob);
    let _ = revenir(&salle, &mut alice, vu, "a7");
    pareils(&mut salle, &mut alice, &mut bob, "les deux d'accord");
    let b = places(&bob);
    assert!(b.iter().any(|(id, x, _)| id == "b" && *x == 77.0), "{b:?}");
}

/// Combien de fois la photo « a » existe, et sur quels tableaux.
fn ou_est_a(s: &Store) -> Vec<String> {
    let la = |b: &&crate::types::Board| b.images.iter().any(|i| i.id == "a");
    (s.project.boards.iter().filter(la))
        .map(|b| b.id.clone())
        .collect()
}

/// Alice range « a » dans un dossier ; Bob, qui ne le sait pas encore, change son ordre. La lettre d'Alice est la première.
fn deux_a_la_fois() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    let mut d = CanvasFolder::new("d", "archive", "");
    d.x = 3000.0;
    alice.create_folder(T, d);
    pareils(&mut salle, &mut alice, &mut bob, "le dossier");
    let dans = alice.project.boards[0].folders[0].child_board_id.clone();
    assert!(alice.ranger_dans_un_dossier(T, "d", &["a"]).is_ok());
    bob.select_image("a".into(), false);
    bob.move_selection_in_stack(T, StackMove::Front);
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    (salle, alice, bob, dans)
}

fn finir(salle: &mut Salle, alice: &mut Store, bob: &mut Store) {
    for _ in 0..3 {
        salle.poster(alice);
        salle.poster(bob);
        salle.livrer(alice);
        salle.livrer(bob);
    }
}

/// **Une photo n'existe qu'une fois** (🐞 372) : dans le dossier où Alice l'a rangée, chez les deux. Bob seul écrit la lettre de
/// plus ; son `Ctrl+Z` et son `Ctrl+Y` ne la ramènent pas sur le tableau.
#[test]
fn double_372_une_photo_rangee_et_remise_en_ordre_n_existe_qu_une_fois() {
    let (mut salle, mut alice, mut bob, dans) = deux_a_la_fois();
    let avant = salle.lettres.len();
    finir(&mut salle, &mut alice, &mut bob);
    assert_eq!(
        salle.lettres.len(),
        avant + 1,
        "une lettre de plus, une seule"
    );
    super::tests::de_la_salle(&mut bob);
    for s in [&alice, &bob] {
        assert_eq!(ou_est_a(s), std::slice::from_ref(&dans));
    }
    for quoi in ["Ctrl+Z", "Ctrl+Y"] {
        match quoi {
            "Ctrl+Z" => bob.undo(),
            _ => bob.redo(),
        };
        assert_eq!(
            ou_est_a(&bob),
            std::slice::from_ref(&dans),
            "{quoi}, tout de suite"
        );
        finir(&mut salle, &mut alice, &mut bob);
        for s in [&alice, &bob] {
            assert_eq!(ou_est_a(s), std::slice::from_ref(&dans), "{quoi}");
        }
    }
}

/// **La même scène sans fermer Glucose** (🐞 577) : Bob écrit dans un texte sans réseau, Alice le range ; la lettre de Bob part après.
/// Ses mots se lisent chez les deux, une fois.
#[test]
fn double_577_range_par_l_une_et_ecrit_par_l_autre_sans_reseau() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::text("t", 0.0, 900.0, "avant"));
    let mut d = CanvasFolder::new("d", "archive", "");
    d.x = 3000.0;
    alice.create_folder(T, d);
    pareils(&mut salle, &mut alice, &mut bob, "le dossier et le texte");
    assert!(alice.ranger_dans_un_dossier(T, "d", &["t"]).is_ok());
    bob.ecrire_le_texte(T, "t", "avant, puis Bob");
    finir(&mut salle, &mut alice, &mut bob);
    for s in [&alice, &bob] {
        let mut dits = Vec::new();
        for b in &s.project.boards {
            let notes = b.annotations.iter().filter_map(Annotation::own_text);
            dits.extend(notes.map(|t| (b.id == T, t)));
        }
        assert_eq!(dits, [(false, "avant, puis Bob".to_string())]);
    }
}

/// **Rien ne se perd** : Alice défait son rangement pendant que la lettre de plus voyage. Il en reste une, quelque part.
#[test]
fn double_372_alice_defait_pendant_ce_temps_il_en_reste_une() {
    let (mut salle, mut alice, mut bob, _) = deux_a_la_fois();
    salle.livrer(&mut bob);
    alice.undo();
    salle.poster(&mut alice);
    finir(&mut salle, &mut alice, &mut bob);
    assert_eq!(ou_est_a(&alice).len(), 1, "{:?}", ou_est_a(&alice));
    assert_eq!(ou_est_a(&alice), ou_est_a(&bob));
}

/// **Une copie n'est pas un double** : elle a son nom. Et changer l'ordre d'une photo que personne n'a rangée n'écrit rien de plus.
#[test]
fn double_372_une_copie_reste() {
    let (mut salle, mut alice, mut bob) = depart();
    let mut copie = alice.project.boards[0].images[0].clone();
    copie.id = "copie-de-a".into();
    alice.add_image(T, copie);
    pareils(&mut salle, &mut alice, &mut bob, "la copie");
    let avant = salle.lettres.len();
    bob.select_image("a".into(), false);
    bob.move_selection_in_stack(T, StackMove::Front);
    finir(&mut salle, &mut alice, &mut bob);
    assert_eq!(salle.lettres.len(), avant + 1, "son geste, et lui seul");
    let noms = |s: &Store| {
        s.project.boards[0]
            .images
            .iter()
            .map(|i| i.id.clone())
            .collect::<Vec<_>>()
    };
    assert!(noms(&alice).contains(&"copie-de-a".to_string()));
    assert_eq!(noms(&alice), noms(&bob));
}

/// **REVENIR-2, à deux** (fiche 595) : ma pile dit ce que mes gestes ont poussé, et cela revient ; ce que Bob a mis ailleurs, ou
/// moi, reste. Les deux voient les mêmes places.
#[test]
fn retour_595_a_deux_ce_que_l_autre_a_pose_reste() {
    let (mut salle, mut alice, mut bob) = depart();
    let noms = ["haut", "pousse", "de-bob", "a-moi"];
    for (k, id) in noms.into_iter().enumerate() {
        let mut a = Annotation::text(id, 2000.0 + 900.0 * k as f64, 5000.0, id);
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(600.0), Some(200.0));
        }
        alice.add_annotation(T, a);
    }
    pareils(&mut salle, &mut alice, &mut bob, "les notes");
    let boite = |s: &Store, id: &str| s.project.annotation(T, id).expect("là").bounds();
    let ordre = EnOrdre {
        places: (noms.iter().enumerate())
            .map(|(k, id)| {
                let de = boite(&alice, id);
                let vers = Rect::new(20_000.0, 5000.0 + 250.0 * k as f64, 600.0, 200.0);
                (id.to_string(), de, vers)
            })
            .collect(),
        ..EnOrdre::default()
    };
    let avant = noms.map(|id| boite(&alice, id));
    alice.partager_les_gestes();
    let rang = alice.rang_d_annulation() + 1;
    let fait = alice.appliquer_l_ordre_a_revenir(T, &ordre).expect("posé");
    pareils(&mut salle, &mut alice, &mut bob, "le rangement");
    let ailleurs = |s: &mut Store, id: &str, y: f64| {
        let pose = s.geste_d_agent(|s| s.deplacer_pour_un_agent(T, id, (30_000.0, y)));
        assert!(pose.is_ok());
    };
    ailleurs(&mut bob, "de-bob", 0.0);
    pareils(&mut salle, &mut bob, &mut alice, "Bob déplace");
    ailleurs(&mut alice, "a-moi", 2000.0);
    let pousse = boite(&alice, "pousse").top;
    let grandi =
        alice.geste_d_agent(|s| s.tenir_la_taille_pour_un_agent(T, "haut", 600.0, &|_| 450.0));
    assert!(grandi.is_ok() && boite(&alice, "pousse").top > pousse);
    pareils(&mut salle, &mut alice, &mut bob, "une IA allonge");
    let r = alice.revenir_d_un_ordre(&fait, rang).expect("un retour");
    assert_eq!((r.revenus, r.laisses), (2, 2), "{r:?}");
    assert_eq!(boite(&alice, "pousse"), avant[1]);
    assert_eq!(boite(&alice, "de-bob").left, 30_000.0);
    assert_eq!(boite(&alice, "a-moi").left, 30_000.0);
    pareils(&mut salle, &mut alice, &mut bob, "le retour");
    for id in noms {
        assert_eq!(boite(&alice, id), boite(&bob, id), "{id}");
    }
}

/// **À deux, un cadre que j'ai agrandi garde son agrandissement** (fiche 596) ; celui qui a grandi pour une note reprend sa
/// taille d'avant.
#[test]
fn retour_596_a_deux_un_cadre_agrandi() {
    for a_la_main in [true, false] {
        let (mut salle, mut alice, mut bob) = depart();
        alice.add_annotation(T, Annotation::membrane("m", 3000.0, 5000.0, 900.0, 600.0));
        for (id, x) in [("dedans", 3100.0), ("autre", 3400.0)] {
            let mut a = Annotation::text(id, x, 5100.0, id);
            a.set_membrane_id(Some("m".into()));
            alice.add_annotation(T, a);
        }
        pareils(&mut salle, &mut alice, &mut bob, "la membrane");
        let boite = |s: &Store, id: &str| s.project.annotation(T, id).expect("là").bounds();
        let avant = boite(&alice, "m");
        let loin = |r: Rect| Rect::new(r.left + 20_000.0, r.top, r.width, r.height);
        let ordre = EnOrdre {
            places: ["m", "dedans", "autre"]
                .map(|id| (id.to_string(), boite(&alice, id), loin(boite(&alice, id))))
                .to_vec(),
            ..EnOrdre::default()
        };
        alice.partager_les_gestes();
        let rang = alice.rang_d_annulation() + 1;
        let fait = alice.appliquer_l_ordre_a_revenir(T, &ordre).expect("posé");
        pareils(&mut salle, &mut alice, &mut bob, "le rangement");
        let dx = if a_la_main { 0.0 } else { 40.0 };
        alice.begin_live_edit();
        alice.update_annotation(T, "m", |a| {
            if let Annotation::Membrane { width, .. } = a {
                *width += 300.0;
            }
        });
        alice.select_annotation("dedans".into(), false);
        alice.move_selected(T, dx, 0.0);
        alice.end_live_edit();
        pareils(&mut salle, &mut alice, &mut bob, "le cadre");
        alice.revenir_d_un_ordre(&fait, rang).expect("un retour");
        let ajoute = if a_la_main { 300.0 } else { 0.0 };
        let m = boite(&alice, "m");
        assert_eq!((m.left, m.width), (avant.left, avant.width + ajoute));
        pareils(&mut salle, &mut alice, &mut bob, "le retour");
        assert_eq!(boite(&bob, "m"), m);
    }
}

/// Un document d'avant le 🐞 548 : la note « n » et la photo « p » vivent sur le tableau, et dans le dossier « d ». Sur le tableau, « n »
/// répond à « r » ; dans le dossier, « z » vise « n ».
fn des_doubles_d_avant() -> Project {
    let fleche = |id: &str, de: &str, vers: &str| {
        let mut f = Annotation::arrow(id, 0.0, 0.0, 9.0, 9.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut f
        {
            (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
        }
        f
    };
    let mut p = Project::new("d'avant");
    p.boards.push(Board::new("dedans", "Archives"));
    let photo = BoardImage::new("p", 0.0, 600.0, 10.0, 10.0);
    p.boards[0].id = T.into();
    p.boards[0].folders = vec![CanvasFolder::new("d", "Archives", "dedans")];
    p.boards[0].images = vec![photo.clone()];
    p.boards[0].annotations = vec![
        Annotation::text("n", 900.0, 0.0, "celle du tableau"),
        Annotation::text("r", 900.0, 300.0, "r"),
        fleche("f", "n", "r"),
    ];
    p.boards[1].images = vec![photo];
    p.boards[1].annotations = vec![
        Annotation::text("n", 0.0, 0.0, "celle du dossier"),
        Annotation::text("z", 0.0, 300.0, "z"),
        fleche("g", "z", "n"),
    ];
    p
}

/// Ce que dit la note au bout de cette flèche : sa source, ou sa cible.
fn au_bout(s: &Store, fleche: &str, source: bool) -> String {
    let b = s.project.boards.iter().find(|b| b.id == "dedans");
    let b = b.expect("le dossier");
    let Some(Annotation::Arrow {
        source_id,
        target_id,
        ..
    }) = b.annotation(fleche)
    else {
        panic!("la flèche « {fleche} »");
    };
    let bout = if source { source_id } else { target_id };
    let note = b.annotation(bout.as_deref().expect("un bout"));
    note.and_then(Annotation::own_text).expect("une note")
}

/// **Un double d'avant se range sans que son nom y soit deux fois** : celui qui arrive en prend un neuf, chaque flèche suit la note
/// qu'elle touchait, et `Ctrl+Z` rend tout.
#[test]
fn double_548_celui_qui_arrive_prend_un_nom_neuf_et_ses_fleches_le_suivent() {
    let mut s = Store::new("seul");
    s.load_project(des_doubles_d_avant());
    let avant = s.project.clone();
    let range = s.ranger_dans_un_dossier(T, "d", &["n", "r", "p"]);
    assert!(range.is_ok());
    assert_eq!(
        noms_du_dossier(&s),
        ["f", "g", "n", "n-main", "p", "p-main", "r", "z"]
    );
    assert_eq!(au_bout(&s, "f", true), "celle du tableau");
    assert_eq!(au_bout(&s, "g", false), "celle du dossier");
    assert!(s.undo());
    assert_eq!(s.project, avant);
}

/// Les noms de tout ce que porte le dossier.
fn noms_du_dossier(s: &Store) -> Vec<&str> {
    let b = s.project.boards.iter().find(|b| b.id == "dedans");
    let b = b.expect("le dossier");
    let notes = b.annotations.iter().map(Annotation::id);
    let mut noms: Vec<&str> = notes
        .chain(b.images.iter().map(|i| i.id.as_str()))
        .collect();
    noms.sort_unstable();
    noms
}

/// **Deux appareils le rangent en même temps** : le même nom neuf des deux côtés, donc pas de troisième bloc.
#[test]
fn double_548_deux_appareils_trouvent_le_meme_nom_neuf() {
    let (mut salle, mut alice, mut bob) = depart_de(des_doubles_d_avant());
    for s in [&mut alice, &mut bob] {
        assert!(s.ranger_dans_un_dossier(T, "d", &["n", "r", "p"]).is_ok());
    }
    finir(&mut salle, &mut alice, &mut bob);
    for s in [&alice, &bob] {
        assert_eq!(
            noms_du_dossier(s),
            ["f", "g", "n", "n-main", "p", "p-main", "r", "z"]
        );
        assert_eq!(au_bout(s, "f", true), "celle du tableau");
        assert_eq!(au_bout(s, "g", false), "celle du dossier");
        assert!(
            s.project.boards[0].annotations.is_empty(),
            "rien ne reste dehors"
        );
    }
    assert_eq!(alice.project.boards, bob.project.boards);
}
