//! **Un écart, là où un document n'est pas plat** (🐞 417) : deux onglets, le rideau que Bob montre et celui qu'il garde. Un défaut
//! tombe dans ce que la salle connaît, à n'importe quel étage ; la partie finit comme s'il n'avait jamais eu lieu.

use super::super::super::partager_tests::{ecrire, nomme, ouvrir};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::noms_de_tableaux::{est_d_ici, rideaux_dits};
use crate::store::Ouverture;
use std::collections::BTreeMap;

/// Tout ce que porte un document : chaque tableau, chaque nœud. `a_tous` : sans ce qui n'est que chez son propriétaire.
fn tout(s: &Store, a_tous: bool) -> BTreeMap<String, String> {
    let mut la = BTreeMap::new();
    for b in &s.project.boards {
        if a_tous && est_d_ici(&b.id) {
            continue;
        }
        la.insert(b.id.clone(), b.name.clone());
        for a in &b.annotations {
            let mut a = a.clone();
            if let Annotation::Membrane { curtains, .. } = &mut a {
                curtains.retain(|c| !(a_tous && c.board_id.as_deref().is_some_and(est_d_ici)));
            }
            la.insert(format!("{}/{}", b.id, a.id()), format!("{a:?}"));
        }
        for i in &b.images {
            la.insert(format!("{}/{}", b.id, i.id), format!("{i:?}"));
        }
    }
    la
}

/// Alice et Bob dans la salle. Bob garde un rideau sur « m », et en montre un sur « m2 », dans le second onglet.
fn decor() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    let deux = alice.add_board("Deux");
    for (t, m) in [(&main, "m"), (&deux, "m2")] {
        alice.add_annotation(t, Annotation::membrane(m, 0.0, 0.0, 900.0, 900.0));
        for k in 0..3 {
            let id = format!("{m}-{k}");
            alice.add_annotation(t, Annotation::text(&id, 950.0, 60.0 * k as f64, "d'avant"));
        }
    }
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    bob.proprietaire = Some("Bob".into());
    let elle = CurtainOwner {
        id: "Bob".into(),
        name: "Bob".into(),
        color: "#ff0000".into(),
    };
    for (m, mot) in [("m", "garde"), ("m2", "montre")] {
        let t = bob.creer_un_rideau(m, elle.clone(), 1).unwrap();
        ecrire(&mut bob, &t, mot);
        ecrire(&mut bob, &t, &format!("{mot}-2"));
        if m == "m2" {
            assert!(ouvrir(&mut bob, &t, Ouverture::Montre));
        }
    }
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob)
}

/// Chaque texte et chaque membrane : son tableau, son nom.
fn noeuds(s: &Store) -> Vec<(String, String)> {
    let dans = |b: &crate::types::Board| {
        let noms = b.annotations.iter().map(|a| a.id().to_string());
        noms.map(|a| (b.id.clone(), a)).collect::<Vec<_>>()
    };
    s.project.boards.iter().flat_map(dans).collect()
}

/// Un geste, n'importe où ; sur un nœud qui existait déjà, seulement s'il est à lui.
fn un_geste_ici(s: &mut Store, siens: &[String], neuf: &str, h: &mut Hasard) {
    let la: Vec<_> = (noeuds(s).into_iter())
        .filter(|(_, a)| siens.contains(a) || a.starts_with("seul"))
        .collect();
    let choix = h.sous(6);
    let ou = s.project.boards[h.sous(s.project.boards.len())].id.clone();
    let Some((tableau, un)) = h.choisir(&la).cloned().filter(|_| choix > 1) else {
        // Loin des membranes : posé là où un défaut en a perdu une, il ne lui appartiendrait pas.
        s.add_annotation(&ou, Annotation::text(neuf, 5000.0, 5.0, neuf));
        return;
    };
    match choix {
        2 => s.ecrire_le_texte(&tableau, &un, "récrit"),
        3 => {
            s.en_l_emportant(|s| s.remove_annotations(&tableau, &[un.as_str()]));
        }
        4 => {
            s.set_selected_annotation_ids(vec![un]);
            s.move_selection_in_stack(&tableau, StackMove::Front);
        }
        _ => {
            s.set_selected_annotation_ids(vec![un]);
            s.move_selected(&tableau, 10.0, 5.0);
        }
    }
}

/// Le `k`-ième défaut, dans ce que la salle connaît : un nœud perdu, un nœud changé, un nœud de trop. Bob n'y touche pas.
fn abimer_la(p: &mut Project, k: usize, intouches: &[String], h: &mut Hasard) {
    let quoi = h.sous(3);
    let connus = p.boards.iter_mut().filter(|b| !est_d_ici(&b.id));
    let mut la: Vec<_> = connus
        .filter(|b| {
            b.annotations
                .iter()
                .any(|a| intouches.iter().any(|n| n == a.id()))
        })
        .collect();
    if la.is_empty() {
        return;
    }
    let b = la.swap_remove(h.sous(la.len()));
    let dedans = |a: &Annotation| intouches.iter().any(|n| n == a.id());
    let rangs: Vec<usize> = (0..b.annotations.len())
        .filter(|i| dedans(&b.annotations[*i]))
        .collect();
    let rang = rangs[h.sous(rangs.len())];
    match quoi {
        0 => {
            b.annotations.remove(rang);
        }
        1 => b.annotations[rang].translate(777.0, 0.0),
        _ => {
            // Loin des membranes, et chacun son nom : celle que Bob glisse ou retire emporterait le sien, et ce serait son geste.
            let fantome = Annotation::text(format!("fantome{k}"), -5000.0, 0.0, "né d'un défaut");
            b.annotations.insert(rang, fantome);
        }
    }
}

/// Rend le document de Bob à la fin, et combien d'écarts son retour a trouvés.
fn une_partie_ici(graine: u64, defauts: usize) -> (BTreeMap<String, String>, usize) {
    let mut h = Hasard::de(graine);
    let (mut salle, mut alice, bob) = decor();
    let vu = salle.lettres.len() as u64;
    let mut bob = ferme(&bob);
    let mut fichier = Fichier::au_calme(&bob.project);
    let noms = noeuds(&bob).into_iter().map(|n| n.1);
    let (siens, mut autres): (Vec<String>, Vec<String>) = noms.partition(|_| h.sous(2) == 0);
    // La salle ne connaît pas le rideau qu'il garde : elle ne saurait pas rendre sa porte (l'épreuve d'après).
    autres.retain(|n| n != "m");
    let a_elle: Vec<String> = ["m-0", "m-1", "m2-0", "m2-1"].map(String::from).into();
    for n in 0..3 {
        un_geste_ici(&mut alice, &a_elle, &format!("a{n}"), &mut h);
    }
    salle.poster(&mut alice);
    let mut sort = Hasard::de(graine ^ 0x417);
    let quand = graine as usize % 5;
    for n in 0..5 {
        if n == quand && defauts > 0 {
            (0..defauts).for_each(|k| abimer_la(&mut bob.project, k, &autres, &mut sort));
            fichier.ajouter(nature::INSTANTANE, &contenu_instantane(&bob.project));
        }
        // Une fois sur cinq, le rideau gardé se montre, loin de la salle.
        let garde = rideaux_dits(&bob.project).find(|r| est_d_ici(r));
        match garde.map(str::to_string).filter(|_| h.sous(5) == 0) {
            Some(t) => {
                let t = nomme(&bob, &t);
                ouvrir(&mut bob, &t, Ouverture::Montre);
            }
            None => un_geste_ici(&mut bob, &siens, &format!("seul{n}"), &mut h),
        }
        fichier.gestes(&mut bob);
    }
    let revenu = revenir(&salle, &mut bob, vu, &fichier);
    for _ in 0..3 {
        salle.poster(&mut bob);
        salle.poster(&mut alice);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
    }
    assert_eq!(tout(&alice, true), tout(&bob, true), "graine {graine}");
    for t in rideaux_dits(&bob.project) {
        assert!(bob.membrane_du_rideau(t).is_some(), "graine {graine} : {t}");
    }
    (tout(&bob, false), revenu.ecarts.len())
}

/// **La même partie, avec et sans défaut, finit pareille**, rideaux et second onglet compris ; et sans défaut, aucun travail n'est
/// pris pour un écart.
#[test]
fn ecart_417_singe_aussi_dans_les_rideaux_et_le_second_onglet() {
    let mut vus = 0;
    for graine in 0..1500 {
        let (sans, rien) = une_partie_ici(graine, 0);
        assert_eq!(rien, 0, "graine {graine} : un travail pris pour un écart");
        let (avec, ecarts) = une_partie_ici(graine, 1 + graine as usize % 3);
        let autres: Vec<_> = (avec.iter().filter(|n| sans.get(n.0) != Some(n.1)))
            .chain(sans.iter().filter(|n| avec.get(n.0) != Some(n.1)))
            .collect();
        assert!(autres.is_empty(), "graine {graine} : {autres:#?}");
        vus += ecarts;
    }
    assert!(vus > 1000, "{vus} écarts seulement");
}

/// **Un défaut emporte la membrane d'un rideau que Bob garde pour lui** : la salle rend la membrane, sans cette porte qu'elle n'a
/// jamais vue. Le rideau n'est pas perdu : il s'ouvre comme un onglet, ses mots dedans, et rien n'en part.
#[test]
fn ecart_417_un_rideau_garde_sans_sa_membrane_reste_un_onglet() {
    let (mut salle, mut alice, bob) = decor();
    let vu = salle.lettres.len() as u64;
    let mut bob = ferme(&bob);
    let mut fichier = Fichier::au_calme(&bob.project);
    let main = bob.project.boards[0].id.clone();
    bob.project.boards[0].annotations.retain(|a| a.id() != "m");
    fichier.ajouter(nature::INSTANTANE, &contenu_instantane(&bob.project));
    revenir(&salle, &mut bob, vu, &fichier);
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    assert!(bob.project.annotation(&main, "m").is_some(), "rendue");
    assert!(alice.project.annotation(&main, "m").is_some(), "chez elle");
    let garde = (bob.project.boards.iter()).find(|b| b.annotation("garde").is_some());
    let garde = garde.expect("ses mots sont là").id.clone();
    assert!(bob.onglets().any(|o| o.0 == garde), "et s'ouvrent");
    assert!(!format!("{:?}", salle.lettres).contains("\"garde\""));
}
