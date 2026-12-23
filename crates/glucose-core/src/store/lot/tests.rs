//! Les épreuves du lot (fiche 51 § 2).
//!
//! La preuve forte est un **aller-retour** : ce qu'on colle, re-extrait, redonne le lot
//! d'origine — à ses identifiants près, et rien d'autre. La comparaison passe par la forme
//! `Debug` du lot, où chaque identifiant est une chaîne entre guillemets : remplacer chaque
//! identifiant neuf par l'ancien, guillemets compris, ne peut toucher que des identifiants.

use super::*;
use crate::store::Sujet;
use crate::types::{BoardImage, Domain, DomainAssignment};

const B: &str = "main";

/// Aucune réponse donnée, à cet instant.
fn ne_a(instant: i64) -> Reponses {
    Reponses {
        instant,
        ..Reponses::default()
    }
}

/// Une membrane qui possède une image, un texte qui porte un domaine, une flèche qui relie le
/// texte à l'image, une autre vers un texte resté dehors.
fn scene() -> Store {
    let mut s = Store::new("source");
    s.try_add_domain(Domain {
        id: "d-art".into(),
        name: "Art".into(),
        color: "#ff0000".into(),
        icon: "A".into(),
        defini_a: 0,
    })
    .expect("un domaine");
    s.add_annotation(B, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    s.add_image(B, BoardImage::new("i", 50.0, 50.0, 80.0, 60.0));
    s.add_annotation(B, Annotation::text("t", 500.0, 0.0, "Bonjour"));
    s.add_annotation(B, Annotation::text("dehors", 900.0, 0.0, "Ailleurs"));
    s.try_assign_domain_to_node(B, "t", "d-art", 0.5)
        .expect("assigné");
    let mut a = Annotation::arrow("a", 500.0, 20.0, 90.0, 80.0);
    let mut b = Annotation::arrow("b", 500.0, 20.0, 900.0, 20.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut a
    {
        *source_id = Some("t".into());
        *target_id = Some("i".into());
    }
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut b
    {
        *source_id = Some("t".into());
        *target_id = Some("dehors".into());
    }
    s.add_annotation(B, a);
    s.add_annotation(B, b);
    s
}

fn selectionner(s: &mut Store, annotations: &[&str]) {
    s.clear_selection();
    s.set_selected_annotation_ids(annotations.iter().map(|a| a.to_string()).collect());
}

/// Le lot, et le centre de sa boîte.
fn lot_et_centre(s: &mut Store, annotations: &[&str]) -> (Project, (f64, f64)) {
    selectionner(s, annotations);
    let lot = s.extraire_la_selection(B).expect("un lot");
    let c = boite_du_contenu(&lot.boards[0])
        .expect("une boîte")
        .center();
    (lot, (c.x, c.y))
}

/// Ce que le lot porte, identifiants neufs remplacés par les anciens.
fn sans_les_noms(lot: &Project, anciens: &Project, poses: &[String]) -> String {
    let b = &anciens.boards[0];
    let vieux = b
        .images
        .iter()
        .map(|i| i.id.clone())
        .chain(b.annotations.iter().map(|a| a.id().to_string()));
    let mut texte = format!("{lot:?}");
    for (neuf, vieux) in poses.iter().zip(vieux) {
        texte = texte.replace(&format!("\"{neuf}\""), &format!("\"{vieux}\""));
    }
    texte
}

/// **Coller puis re-extraire redonne le lot, au bit près, sous des noms neufs.** Le lot passe
/// par l'encodage du document, comme dans le presse-papiers.
///
/// Il se colle dans un document vierge qui porte le même domaine, à sa propre place : collé sur
/// l'original, la membrane copiée tomberait **dans** l'originale et lui appartiendrait — c'est
/// MEMB-1, et ce n'est pas ce que cette épreuve regarde.
#[test]
fn test_lot_1_coller_rend_le_lot_au_bit_pres() {
    let mut s = scene();
    let (lot, centre) = lot_et_centre(&mut s, &["m", "t"]);
    let octets = crate::persist::encode_document(&lot);
    let relu = crate::persist::decode_document(&octets).expect("relu");
    assert_eq!(relu, lot, "le lot traverse l'encodage du document");

    let mut cible = Store::new("source");
    cible
        .try_add_domain(lot.domains[0].clone())
        .expect("le domaine");
    let ancien = scene();
    let avant: HashSet<String> = ancien.project.boards[0]
        .images
        .iter()
        .map(|i| i.id.clone())
        .chain(
            ancien.project.boards[0]
                .annotations
                .iter()
                .map(|a| a.id().to_string()),
        )
        .collect();
    let poses = cible
        .coller_un_lot(B, relu, centre, Provenance::Ailleurs, &ne_a(7))
        .expect("collé");
    assert_eq!(
        poses.len(),
        4,
        "la membrane, son image, le texte, la flèche qui les relie"
    );
    assert!(poses.iter().all(|p| !avant.contains(p)), "des noms neufs");

    let recopie = cible
        .extraire_la_selection(B)
        .expect("le collage est sélectionné");
    assert_eq!(sans_les_noms(&recopie, &lot, &poses), format!("{lot:?}"));
}

/// **Un collage est un geste** : un `Ctrl+Z` le retire en entier, et le document redevient
/// celui d'avant.
#[test]
fn test_lot_2_un_collage_se_defait_d_un_coup() {
    let mut s = scene();
    let (lot, _) = lot_et_centre(&mut s, &["m", "t", "b"]);
    let avant = s.project.clone();
    let profondeur = s.undo_depth();
    s.coller_un_lot(B, lot, (3000.0, 3000.0), Provenance::CeDocument, &ne_a(7))
        .expect("collé");
    assert_eq!(s.undo_depth(), profondeur + 1, "un seul geste");
    assert!(s.undo());
    assert_eq!(s.project, avant, "tout est retiré");
}

/// **Le lot se pose centré sur le curseur**, ses places relatives intactes.
#[test]
fn test_lot_3_le_lot_se_pose_centre_sur_le_curseur() {
    let mut s = scene();
    let (lot, _) = lot_et_centre(&mut s, &["m", "t"]);
    s.coller_un_lot(B, lot, (3000.0, -2000.0), Provenance::CeDocument, &ne_a(7))
        .expect("collé");
    let recopie = s.extraire_la_selection(B).expect("sélectionné");
    let c = boite_du_contenu(&recopie.boards[0])
        .expect("boîte")
        .center();
    assert!((c.x - 3000.0).abs() < 1e-9 && (c.y + 2000.0).abs() < 1e-9);
    let b = &recopie.boards[0];
    let image = &b.images[0];
    let texte = b
        .annotations
        .iter()
        .find(|a| a.own_text().as_deref() == Some("Bonjour"));
    let texte = texte.expect("le texte");
    assert!(
        ((texte.x() - image.x) - 450.0).abs() < 1e-9,
        "écart d'origine : 500 − 50"
    );
}

/// **Une flèche qui relie deux nœuds emportés part avec eux** ; une flèche sélectionnée dont un
/// bout reste dehors part aussi, ce bout libre à sa place.
#[test]
fn test_lot_4_les_fleches_suivent_ce_qu_elles_relient() {
    let mut s = scene();
    let (lot, _) = lot_et_centre(&mut s, &["m", "t", "b"]);
    let poses = s
        .coller_un_lot(B, lot, (0.0, 2000.0), Provenance::CeDocument, &ne_a(7))
        .expect("collé");
    let board = &s.project.boards[0];
    let neuf = |ancien_texte: &str| {
        board
            .annotations
            .iter()
            .find(|a| {
                poses.contains(&a.id().to_string()) && a.own_text().as_deref() == Some(ancien_texte)
            })
            .map(|a| a.id().to_string())
    };
    let t = neuf("Bonjour").expect("le texte collé");
    let i = board
        .images
        .iter()
        .find(|i| poses.contains(&i.id))
        .expect("l'image collée");
    let fleches: Vec<_> = board
        .annotations
        .iter()
        .filter(|a| poses.contains(&a.id().to_string()))
        .filter_map(|a| match a {
            Annotation::Arrow {
                source_id,
                target_id,
                ..
            } => Some((source_id.clone(), target_id.clone())),
            _ => None,
        })
        .collect();
    assert!(
        fleches.contains(&(Some(t.clone()), Some(i.id.clone()))),
        "la flèche qui relie"
    );
    assert!(
        fleches.contains(&(Some(t), None)),
        "le bout dehors devient libre"
    );
    let m = board
        .annotations
        .iter()
        .find(|a| poses.contains(&a.id().to_string()) && matches!(a, Annotation::Membrane { .. }))
        .expect("la membrane collée");
    assert_eq!(
        i.membrane_id.as_deref(),
        Some(m.id()),
        "l'image reste à sa membrane"
    );
    let texte = board
        .annotations
        .iter()
        .find(|a| poses.contains(&a.id().to_string()) && a.own_text().as_deref() == Some("Bonjour"))
        .expect("le texte collé");
    assert_eq!(
        texte.domains()[0].domain_id,
        "d-art",
        "le domaine d'ici, pas un double"
    );
    assert_eq!(s.project.domains.len(), 1);
}

/// **Un lot venu d'ailleurs** retrouve un domaine identique, apporte le sien sinon, et ne vise
/// aucun tableau d'ici.
#[test]
fn test_lot_5_un_lot_venu_d_ailleurs() {
    let mut source = scene();
    let (lot, _) = lot_et_centre(&mut source, &["t"]);
    let domaine_du_lot = lot.domains[0].clone();

    let mut vierge = Store::new("autre");
    vierge
        .coller_un_lot(B, lot.clone(), (0.0, 0.0), Provenance::Ailleurs, &ne_a(7))
        .expect("collé");
    assert_eq!(vierge.project.domains.len(), 1, "le domaine arrive");
    let assigne = |s: &Store| -> Vec<DomainAssignment> {
        s.project.boards[0].annotations[0].domains().to_vec()
    };
    assert_eq!(assigne(&vierge)[0].domain_id, vierge.project.domains[0].id);

    let mut jumeau = Store::new("autre");
    jumeau
        .try_add_domain(domaine_du_lot)
        .expect("le même domaine");
    jumeau
        .coller_un_lot(B, lot, (0.0, 0.0), Provenance::Ailleurs, &ne_a(7))
        .expect("collé");
    assert_eq!(
        jumeau.project.domains.len(),
        1,
        "le domaine identique est retrouvé"
    );
    assert_eq!(assigne(&jumeau)[0].domain_id, "d-art");
}

/// **Supprimer une sélection mêlée est un seul geste.** Les images et les annotations partaient
/// chacune dans le leur : un `Ctrl+Z` n'en rendait que la moitié.
#[test]
fn test_lot_6_supprimer_une_selection_melee_se_defait_d_un_coup() {
    let mut s = scene();
    let avant = s.project.clone();
    s.set_selected_image_ids(vec!["i".into()]);
    s.set_selected_annotation_ids(vec!["t".into(), "dehors".into()]);
    s.delete_selected(B);
    assert!(s.undo());
    assert_eq!(s.project, avant, "un seul Ctrl+Z rend tout");
}

/// **Un lot collé dans une membrane lui appartient ; une flèche libre non** (singe du 06/12) : le
/// texte et l'image tombés dans la membrane d'accueil la prennent, la flèche reste sans membrane.
#[test]
fn test_lot_7_ce_qui_tombe_dans_une_membrane_lui_appartient_sauf_la_fleche() {
    let mut source = Store::new("source");
    source.add_annotation(B, Annotation::text("t", 100.0, 100.0, "dedans"));
    source.add_image(B, BoardImage::new("i", 200.0, 200.0, 40.0, 40.0));
    source.add_annotation(B, Annotation::arrow("f", 150.0, 150.0, 300.0, 300.0));
    let (lot, _) = lot_et_centre(&mut source, &["t", "f"]);
    let mut lot = lot;
    let image = source.project.boards[0].images[0].clone();
    lot.boards[0].images.push(image);

    let mut cible = Store::new("cible");
    cible.add_annotation(B, Annotation::membrane("M", 0.0, 0.0, 1000.0, 1000.0));
    let poses = cible
        .coller_un_lot(B, lot, (500.0, 500.0), Provenance::Ailleurs, &ne_a(7))
        .expect("collé");
    assert_eq!(poses.len(), 3);
    let b = &cible.project.boards[0];
    for i in &b.images {
        assert_eq!(i.membrane_id.as_deref(), Some("M"), "l'image {}", i.id);
    }
    for a in &b.annotations {
        match a {
            Annotation::Arrow { membrane_id, .. } => assert_eq!(*membrane_id, None, "la flèche"),
            Annotation::Text { membrane_id, .. } => {
                assert_eq!(membrane_id.as_deref(), Some("M"), "le texte");
            }
            _ => {}
        }
    }
}

/// **Une référence vers un tableau d'ici survit au collage dans ce document, pas ailleurs.**
#[test]
fn test_lot_8_une_reference_a_un_tableau_suit_la_provenance() {
    let mut source = Store::new("source");
    source.add_annotation(B, Annotation::membrane("m", 0.0, 0.0, 200.0, 200.0));
    if let Some(Annotation::Membrane { mirror_of, .. }) = source.project.boards[0]
        .annotations
        .iter_mut()
        .find(|a| a.id() == "m")
    {
        *mirror_of = Some(B.to_string());
    }
    let (lot, _) = lot_et_centre(&mut source, &["m"]);
    let miroir = |s: &Store| match &s.project.boards[0].annotations[0] {
        Annotation::Membrane { mirror_of, .. } => mirror_of.clone(),
        _ => panic!("une membrane"),
    };
    let mut ici = Store::new("ici");
    ici.coller_un_lot(B, lot.clone(), (0.0, 0.0), Provenance::CeDocument, &ne_a(7))
        .expect("collé");
    assert_eq!(
        miroir(&ici).as_deref(),
        Some(B),
        "ce document : le tableau est le même"
    );
    let mut ailleurs = Store::new("ailleurs");
    ailleurs
        .coller_un_lot(B, lot, (0.0, 0.0), Provenance::Ailleurs, &ne_a(7))
        .expect("collé");
    assert_eq!(
        miroir(&ailleurs),
        None,
        "ailleurs : il n'y a plus de tableau à viser"
    );
}

/// L'inventaire d'un lot : ses images, ses annotations, ses clés d'image sans doublon, triées.
#[test]
fn test_lot_9_l_inventaire_dit_ce_que_le_lot_porte() {
    let mut s = Store::new("inv");
    for (id, src) in [("a", "z.png"), ("b", "a.png"), ("c", "z.png")] {
        let mut i = BoardImage::new(id, 0.0, 0.0, 10.0, 10.0);
        i.src = Some(src.into());
        s.add_image(B, i);
    }
    s.add_annotation(B, Annotation::text("t", 500.0, 0.0, "x"));
    s.clear_selection();
    s.set_selected_image_ids(vec!["a".into(), "b".into(), "c".into()]);
    s.set_selected_annotation_ids(vec!["t".into()]);
    let lot = s.extraire_la_selection(B).expect("un lot");
    let inv = inventaire(&lot);
    let mut images = inv.images.clone();
    images.sort();
    assert_eq!(images, ["a", "b", "c"]);
    assert_eq!(inv.annotations, ["t"]);
    assert_eq!(inv.cles, ["a.png", "z.png"]);
}

/// Un document dont le texte « t » porte des domaines nés à ces instants, et le lot de ce texte.
fn portant(domaines: &[(&str, i64)]) -> (Store, Project) {
    let mut s = Store::new("autre");
    s.add_annotation(B, Annotation::text("t", 0.0, 0.0, "Bonjour"));
    for (nom, instant) in domaines {
        let allure = ("#0af".to_string(), "X".to_string());
        let id = s.creer_un_domaine(nom, allure, *instant).expect("libre");
        s.try_assign_domain_to_node(B, "t", &id, 0.5)
            .expect("assigné");
    }
    let (lot, _) = lot_et_centre(&mut s, &["t"]);
    (s, lot)
}

/// Les domaines du dernier texte posé.
fn portes(s: &Store) -> Vec<&str> {
    let dernier = s.project.boards[0].annotations.last().expect("posé");
    let portes = dernier.domains().iter();
    portes.map(|d| d.domain_id.as_str()).collect()
}

/// **La même naissance se réunit sans rien demander**, même renommée depuis : l'identité entre avec
/// le domaine, et un second collage le retrouve.
#[test]
fn collage_506_la_meme_naissance_se_reunit() {
    let (_, lot) = portant(&[("Eau", 5)]);
    let mut ici = Store::new("ici");
    let poses = ici.coller_un_lot(B, lot.clone(), (0.0, 0.0), Provenance::Ailleurs, &ne_a(7));
    assert_eq!(poses.map(|p| p.len()), Ok(1));
    assert_eq!(portes(&ici), ["eau@5"], "il garde son identité");
    ici.project.domains[0].name = "Eau douce".into();
    let poses = ici.coller_un_lot(B, lot, (0.0, 0.0), Provenance::Ailleurs, &ne_a(8));
    assert_eq!(poses.map(|p| p.len()), Ok(1));
    assert_eq!(ici.project.domains.len(), 1, "pas un second");
    assert_eq!(portes(&ici), ["eau@5"]);
}

/// **Deux naissances d'un même nom : rien n'entre avant la réponse.** « Le même » le réunit ; un nom
/// précisé en fait un autre ; et tout se défait d'un seul geste.
#[test]
fn collage_506_deux_naissances_attendent_une_reponse() {
    let (_, lot) = portant(&[("eau", 6), ("Feu", 6)]);
    let (ici, _) = portant(&[("Eau", 5)]);
    let coller = |sujet: Option<Sujet>| {
        let mut s = ici.clone();
        let mut reponses = ne_a(7);
        reponses
            .sujets
            .extend(sujet.map(|x| ("eau@6".to_string(), x)));
        let rendu = s.coller_un_lot(B, lot.clone(), (0.0, 0.0), Provenance::Ailleurs, &reponses);
        (s, rendu)
    };
    let (s, rendu) = coller(None);
    let noms = rendu.expect_err("il attend");
    assert_eq!(noms.len(), 1, "« Feu » est libre");
    assert_eq!((&*noms[0].id, &*noms[0].nom), ("eau@6", "eau"));
    assert_eq!(s.project, ici.project, "rien n'est entré");
    for (sujet, attendus) in [
        (Sujet::LeMeme, ["eau@5", "feu@6"]),
        (Sujet::Autre("Eau du jeu".into()), ["eau@6", "feu@6"]),
    ] {
        let (mut s, rendu) = coller(Some(sujet));
        assert_eq!(rendu.map(|p| p.len()), Ok(1));
        assert_eq!(portes(&s), attendus);
        assert!(s.undo());
        assert_eq!(s.project, ici.project, "un seul geste");
    }
}

/// **Un texte qui portait les deux noms ne porte le domaine réuni qu'une fois**, et chaque domaine
/// reste à sa place : ceux qu'on reconnaît ne décalent pas les autres.
#[test]
fn collage_506_deux_domaines_reunis_se_portent_une_fois() {
    let (_, lot) = portant(&[("Lac", 5), ("eau", 6)]);
    let (mut ici, _) = portant(&[("Lac", 5)]);
    ici.project.domains[0].name = "Eau".into();
    let mut reponses = ne_a(7);
    reponses.sujets.insert("eau@6".into(), Sujet::LeMeme);
    let poses = ici.coller_un_lot(B, lot, (0.0, 0.0), Provenance::Ailleurs, &reponses);
    assert_eq!(poses.map(|p| p.len()), Ok(1));
    assert_eq!(portes(&ici), ["lac@5"]);
}

/// **Coller dans son propre document ne demande rien**, même d'un domaine que rien ne date ; retiré
/// depuis la copie, il revient avec son identité.
#[test]
fn collage_506_dans_son_document_rien_ne_se_demande() {
    let (mut s, lot) = portant(&[("Eau", 5)]);
    s.project.domains[0].name = "Eau douce".into();
    let poses = s.coller_un_lot(B, lot.clone(), (0.0, 0.0), Provenance::CeDocument, &ne_a(7));
    assert_eq!(poses.map(|p| p.len()), Ok(1));
    assert_eq!(s.project.domains.len(), 1);
    s.project.domains.clear();
    let poses = s.coller_un_lot(B, lot, (0.0, 0.0), Provenance::CeDocument, &ne_a(8));
    assert_eq!(poses.map(|p| p.len()), Ok(1));
    assert_eq!(portes(&s), ["eau@5"]);
}

/// **Un domaine d'un ancien document, qui ne dit pas où il est né, se reconnaît dans le sien** même
/// renommé ; et celui qu'on reconnaît ne prend pas la place d'un autre qui entre : chacun son poids.
#[test]
fn collage_506_un_ancien_domaine_renomme_garde_sa_place() {
    let mut s = scene();
    s.project.domains[0].id = "domain-1".into();
    for a in &mut s.project.boards[0].annotations {
        a.domains_mut().clear();
    }
    s.try_assign_domain_to_node(B, "t", "domain-1", 0.5)
        .expect("assigné");
    let allure = ("#0af".to_string(), "X".to_string());
    let feu = s.creer_un_domaine("Feu", allure, 5).expect("libre");
    s.try_assign_domain_to_node(B, "t", &feu, 1.0)
        .expect("assigné");
    let (lot, _) = lot_et_centre(&mut s, &["t"]);
    s.project.domains[0].name = "Peinture".into();
    s.project.domains.pop();
    let poses = s.coller_un_lot(B, lot, (0.0, 0.0), Provenance::CeDocument, &ne_a(7));
    assert_eq!(poses.map(|p| p.len()), Ok(1));
    let noms: Vec<&str> = s.project.domains.iter().map(|d| &*d.name).collect();
    assert_eq!(noms, ["Peinture", "Feu"]);
    let dernier = s.project.boards[0].annotations.last().expect("posé");
    let portes = dernier.domains().iter();
    let portes: Vec<_> = portes.map(|d| (&*d.domain_id, d.weight)).collect();
    assert_eq!(portes, [("domain-1", 0.5), ("feu@5", 1.0)]);
}
