//! **Une série de lettres se pose d'un coup** : mes gestes attendent, ceux des autres arrivent tous ensemble, au retour du
//! réseau. Le document finit exactement comme si chaque lettre était venue seule, et le passé ne montre jamais le tableau
//! sans mes gestes.
//!
//! La salle simulée compare les deux à chaque livraison : toutes les épreuves et tous les singes d'un canevas partagé y
//! passent.

use super::singe_tests::arrondir;
use super::*;

/// Les nœuds d'un document, par leur nom. Sans les flèches : elles partent avec leur bout, qu'un autre retire.
fn noms(p: &Project) -> HashSet<String> {
    p.boards.iter().flat_map(noms_du_tableau).collect()
}

fn noms_du_tableau(b: &crate::types::Board) -> impl Iterator<Item = String> + '_ {
    let notes = b.annotations.iter();
    let notes = notes.filter(|a| !matches!(a, crate::types::Annotation::Arrow { .. }));
    (notes.map(|a| a.id().to_string())).chain(b.images.iter().map(|i| i.id.clone()))
}

/// Un geste glissé puis repris se recalcule : au dernier chiffre près, le même document.
fn dit(p: &Project) -> String {
    arrondir(&format!("{:?} {:?}", p.boards, p.domains))
}

/// Ce que l'histoire écrit, rejoué depuis `avant` : le document après chaque geste.
fn rejouer(avant: &Project, qui: &mut Store) -> Vec<Project> {
    let mut projet = avant.clone();
    let ecrits = qui.journal.prendre_les_ecrits();
    let etats = ecrits.iter().map(|tx| {
        assert!(tx.apply(&mut projet), "l'histoire se rejoue");
        projet.clone()
    });
    etats.collect()
}

/// **Ce qui attend, posé d'un coup et lettre après lettre** : le même document, et les mêmes pertes dites.
pub(super) fn d_un_coup_comme_une_a_une(qui: &Store) {
    let neuves = |p: &&Participation| p.arrivees.iter().filter(|a| a.n > p.confirme).count() > 1;
    let Some(p) = qui.partage.as_ref().filter(neuves) else {
        return;
    };
    let arrive = format!("{:?}", p.arrivees);
    // Défaire puis refaire mille fois un de mes glissers use ses décimales : posées une à une, les lettres disaient alors
    // remplacé ce qui ne l'était pas.
    let j_ai_glisse = format!("{:?}", p.en_attente).contains("Deplacement");
    let (mut serie, mut seules) = (qui.clone(), qui.clone());
    for s in [&mut serie, &mut seules] {
        s.partager_les_gestes();
        s.journal.prendre_les_ecrits();
    }
    seules.partage.as_mut().unwrap().une_a_une = true;
    let avant = serie.project.clone();
    let (dits, dits_seules) = (
        serie.appliquer_les_arrivees(),
        seules.appliquer_les_arrivees(),
    );
    assert_eq!(
        dit(&serie.project),
        dit(&seules.project),
        "la série, et les lettres seules"
    );
    let perdus = |d: &[Croisement]| -> Vec<String> {
        let d = d.iter().filter(|c| !c.ici_l_emporte);
        d.map(|c| arrondir(&format!("{c:?}"))).collect()
    };
    let (dits, dits_seules) = (perdus(&dits), perdus(&dits_seules));
    if j_ai_glisse {
        let invente = dits.iter().find(|d| !dits_seules.contains(d));
        assert_eq!(invente, None, "une perte que personne n'a vue");
    } else {
        assert_eq!(dits, dits_seules, "ce qu'un autre a remplacé, dit");
    }
    let etats = rejouer(&avant, &mut serie);
    let fin = etats.last().unwrap_or(&avant);
    assert_eq!(dit(fin), dit(&serie.project), "l'histoire mène au document");
    // Un nœud d'ici dont aucune lettre arrivée ne parle est là tout du long, partout où son tableau y est : un autre qui retire
    // l'onglet l'emporte sans le nommer, et l'onglet rendu le montre aussitôt (🐞 388).
    let mut restent = &noms(&avant) & &noms(&serie.project);
    restent.retain(|nom| !arrive.contains(nom.as_str()));
    for (i, etat) in etats.iter().enumerate() {
        let mut la = noms(etat);
        for b in &avant.boards {
            if etat.boards.iter().all(|e| e.id != b.id) {
                la.extend(noms_du_tableau(b));
            }
        }
        let cache = restent.iter().find(|nom| !la.contains(*nom));
        assert_eq!(
            cache, None,
            "le geste {i} de l'histoire cache un nœud d'ici"
        );
    }
}

/// Quarante gestes à moi, quarante reçus : le travail suit la somme, pas le produit, et chaque lettre garde son auteur.
#[test]
fn serie_une_longue_coupure_refait_mes_gestes_une_fois() {
    let (mut salle, mut alice, mut bob) = super::tests::depart();
    for k in 0..40 {
        bob.update_image("main", "a", |i| i.x = f64::from(k + 1));
        bob.partager_les_gestes();
        let note = crate::types::Annotation::text(format!("n{k}"), 0.0, 0.0, "x");
        alice.add_annotation("main", note);
        alice.partager_les_gestes();
    }
    salle.poster(&mut bob);
    alice.journal.prendre_les_ecrits();
    salle.livrer(&mut alice);
    let ecrits = alice.journal.prendre_les_ecrits_signes();
    assert_eq!(ecrits.len(), 40, "chaque lettre garde son geste");
    let de_bob = |e: &&crate::store::journal::Ecrit| matches!(&e.main, Main::Participant { marque, .. } if marque == "k3");
    assert_eq!(ecrits.iter().filter(de_bob).count(), 40, "et son auteur");
    let combien: usize = ecrits.iter().map(|e| e.transaction.edits.len()).sum();
    assert!(combien < 4 * 80, "{combien} éditions pour 80 gestes");
}

/// **La salle redit ce qu'elle a déjà dit** — une connexion rouverte le fait : dans une même série, une lettre ne se pose qu'une fois.
#[test]
fn serie_une_lettre_redite_ne_se_rejoue_pas() {
    let (mut salle, mut alice, mut bob) = super::tests::depart();
    for _ in 0..2 {
        bob.select_image("a".into(), false);
        bob.move_selected("main", 10.0, 0.0);
        bob.partager_les_gestes();
    }
    salle.poster(&mut bob);
    alice.journal.prendre_les_ecrits();
    salle.mettre_en_file(&mut alice, &[]);
    salle.mettre_en_file(&mut alice, &[]);
    alice.appliquer_les_arrivees();
    assert_eq!(
        alice.journal.prendre_les_ecrits().len(),
        2,
        "deux lettres, deux gestes"
    );
    assert_eq!(ecart(&alice, &bob), 0.0);
}

/// Ce qui sépare au plus deux canevas, photo par photo.
fn ecart(a: &Store, b: &Store) -> f64 {
    let place = |s: &Store| -> HashMap<String, (f64, f64)> {
        let i = s.project.boards[0].images.iter();
        i.map(|i| (i.id.clone(), (i.x, i.y))).collect()
    };
    let (a, b) = (place(a), place(b));
    assert_eq!(a.len(), b.len());
    let d = a.iter().map(|(nom, (x, y))| {
        let (u, v) = b[nom];
        (x - u).abs().max((y - v).abs())
    });
    d.fold(0.0, f64::max)
}

/// **Deux appareils glissent les mêmes photos et reçoivent la salle par séries tirées au sort**, mille fois : jamais
/// découpées pareil, elles ne les séparent pas de plus d'un milliardième de pixel.
#[test]
fn serie_mille_retours_ne_separent_pas_deux_appareils() {
    for graine in 0..4 {
        let mut h = crate::hasard::Hasard::de(graine);
        let (mut salle, alice, bob) = super::tests::depart();
        let mut tous = [alice, bob];
        for _ in 0..4000 {
            let qui = &mut tous[h.sous(2)];
            qui.select_image(["a", "b", "c"][h.sous(3)].into(), false);
            qui.move_selected("main", h.reel() * 90.0 - 45.0, h.reel() * 90.0 - 45.0);
            qui.partager_les_gestes();
            if h.sous(2) == 0 {
                salle.poster(qui);
            }
            let vues = h.sous(salle.lettres.len() + 1) as u64;
            let plus_tard: Vec<u64> = (vues + 1..=salle.lettres.len() as u64).collect();
            let qui = &mut tous[h.sous(2)];
            salle.mettre_en_file(qui, &plus_tard);
            qui.appliquer_les_arrivees();
        }
        tous.iter_mut().for_each(|s| salle.poster(s));
        for s in &mut tous {
            salle.mettre_en_file(s, &[]);
            s.appliquer_les_arrivees();
        }
        let e = ecart(&tous[0], &tous[1]);
        assert!(e < 1e-9, "graine {graine} : {e:e}");
    }
}

/// **Un autre retire mon onglet, puis se reprend, pendant que j'y écris hors ligne.** Ses lettres arrivent ensemble : l'onglet
/// rendu montre aussitôt mon texte, à chaque pas de la Time Machine (🐞 388).
#[test]
fn serie_un_onglet_rendu_montre_aussitot_ce_que_j_y_ai_ecrit() {
    let (mut salle, mut alice, mut bob) = super::tests::depart();
    let b = alice.add_board("B");
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    alice.add_annotation(&b, crate::types::Annotation::text("n", 0.0, 0.0, "x"));
    alice.partager_les_gestes();
    assert!(bob.try_remove_board(&b).is_ok());
    salle.poster(&mut bob);
    assert!(bob.undo());
    salle.poster(&mut bob);
    bob.update_image("main", "a", |i| i.x = 50.0);
    salle.poster(&mut bob);
    let avant = alice.project.clone();
    alice.journal.prendre_les_ecrits();
    salle.livrer(&mut alice);
    let mut rendu = 0;
    for etat in rejouer(&avant, &mut alice) {
        if let Some(b) = etat.boards.iter().find(|x| x.id == b) {
            assert_eq!(b.annotations.len(), 1, "l'onglet rendu, sans mon texte");
            rendu += 1;
        }
    }
    assert!(rendu > 0, "aveugle");
}
