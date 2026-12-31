//! RESERVE-1 : ce qu'un champ inconnu devient quand son nœud change, ici et chez les autres.
//!
//! **Chaque champ d'essai dit ce qu'il décrit** : la « traduction » est le texte même, la « capture » le texte et sa place. Un
//! champ périmé se voit alors tout seul ([`mensonge`]), sans savoir quel geste l'a laissé.

use super::*;
use crate::curtain_model::{create_curtain, CurtainOwner};

const T: &str = "main";

pub(in crate::store) fn champ(nom: &str, garde: u8, valeur: &str) -> Inconnu {
    Inconnu {
        nom: nom.into(),
        garde,
        valeur: valeur.as_bytes().to_vec(),
    }
}

/// Le texte et la place, tels que la « capture » les dit. Aucun nombre ici n'a de décimale.
fn vu(a: &Annotation) -> String {
    let texte = a.own_text().unwrap_or_default();
    format!("{texte} @ {} {}", a.x() as i64, a.y() as i64)
}

/// **Ce qu'une version qui connaît ces champs y écrirait.** La garde de la « capture » n'est écrite nulle part : une version
/// d'après a pu en inventer une.
pub(in crate::store) fn decrire(a: &mut Annotation) {
    let texte = a.own_text().unwrap_or_default();
    let champs = vec![
        champ("seul", Inconnu::SEUL, "je reste"),
        champ("traduction", Inconnu::AU_CONTENU, &texte),
        champ("capture", 9, &vu(a)),
    ];
    *a.reserve_mut() = Reserve::de(champs);
}

pub(in crate::store) fn decrit(id: &str, x: f64, texte: &str) -> Annotation {
    let mut a = Annotation::text(id, x, 0.0, texte);
    decrire(&mut a);
    a
}

/// Les noms des champs que ce nœud porte.
pub(in crate::store) fn noms(a: &Annotation) -> Vec<&str> {
    (a.reserve().champs().iter())
        .map(|c| c.nom.as_str())
        .collect()
}

/// **Le premier champ faux du document**, ou le premier nœud qui a perdu ce qui ne tenait qu'à lui.
pub(in crate::store) fn mensonge(p: &Project) -> Option<String> {
    let notes = p.boards.iter().flat_map(|b| &b.annotations);
    notes
        .filter_map(|a| {
            let texte = a.own_text().unwrap_or_default();
            let faux = (a.reserve().champs().iter()).find(|c| match c.nom.as_str() {
                "traduction" => c.valeur != texte.as_bytes(),
                "capture" => c.valeur != vu(a).as_bytes(),
                _ => false,
            });
            let seul = noms(a).contains(&"seul");
            (faux.is_some() || !seul).then(|| format!("{} : {:?}, {faux:?}", a.id(), vu(a)))
        })
        .next()
}

fn change(a: &Annotation, f: impl FnOnce(&mut Annotation)) -> Annotation {
    let mut z = a.clone();
    f(&mut z);
    z
}

fn ecrire(a: &mut Annotation, mot: &str) {
    if let Annotation::Text { text, .. } = a {
        *text = mot.into();
    }
}

// ── La fusion ───────────────────────────────────────────────────────────────

/// **Deux mains au même instant** : l'une, qui ne connaît pas la traduction, corrige le texte ; l'autre la refait. Dans les deux
/// ordres, il n'en reste aucune qui soit fausse.
#[test]
fn reserve_1_traduire_et_corriger_en_meme_temps_ne_laisse_rien_de_faux() {
    let depart = decrit("t", 0.0, "Bonjour");
    let corrige = change(&depart, |a| {
        ecrire(a, "Bonsoir");
        *a.reserve_mut() = a.reserve().sans(|c| c.nom == "seul");
    });
    let traduit = change(&depart, |a| {
        let champs = vec![
            champ("seul", 0, "je reste"),
            champ("traduction", 1, "Hello"),
            champ("capture", 9, &vu(a)),
        ];
        *a.reserve_mut() = Reserve::de(champs);
    });
    for (premier, second) in [(&corrige, &traduit), (&traduit, &corrige)] {
        let (present, _) = Annotation::fondre(&depart, &depart, premier);
        assert_eq!(present, *premier, "seul, un geste se pose tel quel");
        let (fondu, pris) = Annotation::fondre(&present, &depart, second);
        assert_eq!(fondu.own_text().as_deref(), Some("Bonsoir"));
        assert_eq!(noms(&fondu), ["seul"]);
        assert!(pris.is_empty(), "personne n'a rien perdu : {pris:?}");
    }
}

/// **Ce qu'une version d'avant ne touche pas reste** : elle déplace, l'autre traduit.
#[test]
fn reserve_1_deplacer_laisse_la_traduction_et_ote_la_capture() {
    let depart = Annotation::text("t", 0.0, 0.0, "Bonjour");
    let decrit = change(&depart, decrire);
    let deplace = change(&depart, |a| a.translate(30.0, 0.0));
    for (premier, second) in [(&decrit, &deplace), (&deplace, &decrit)] {
        let (present, _) = Annotation::fondre(&depart, &depart, premier);
        let (fondu, _) = Annotation::fondre(&present, &depart, second);
        assert_eq!(noms(&fondu), ["seul", "traduction"]);
        assert_eq!(fondu.x() as i64, 30);
    }
}

/// Deux champs de deux mains restent tous les deux ; le même, qui ne tient qu'à lui, changé des deux côtés : le geste l'emporte
/// et le dit.
#[test]
fn reserve_1_les_champs_se_fondent_un_par_un() {
    let depart = Annotation::text("t", 0.0, 0.0, "Bonjour");
    let avec = |nom: &str, valeur: &str| {
        change(&depart, |a| {
            *a.reserve_mut() = Reserve::de(vec![champ(nom, 0, valeur)]);
        })
    };
    let (fondu, pris) = Annotation::fondre(&avec("a", "1"), &depart, &avec("b", "2"));
    assert_eq!((noms(&fondu), pris.len()), (vec!["a", "b"], 0));
    let (fondu, pris) = Annotation::fondre(&avec("a", "1"), &depart, &avec("a", "2"));
    assert_eq!(fondu.reserve().champs()[0].valeur, b"2");
    assert_eq!(pris, ["reserve"]);
    let (_, pris) = Annotation::fondre(&avec("a", "2"), &depart, &avec("a", "2"));
    assert!(pris.is_empty(), "la même valeur n'est pas un conflit");
}

/// **Le contour d'Alice et le halo éteint par Bob se gardent tous les deux** (CONTOUR-1) : deux champs, pas un.
#[test]
fn contour_709_le_contour_et_le_halo_se_fondent() {
    use crate::types::{Contour, Tour};
    let depart = Annotation::text("t", 0.0, 0.0, "Bonjour");
    let alice = change(&depart, |a| a.poser_le_contour(Some(Contour::Carre)));
    let bob = change(&depart, |a| a.poser_le_halo(false));
    for (premier, second) in [(&alice, &bob), (&bob, &alice)] {
        let (fondu, pris) = Annotation::fondre(premier, &depart, second);
        let attendu = Tour {
            contour: Contour::Carre,
            halo: false,
            choisi: true,
        };
        assert_eq!((fondu.tour(), pris.len()), (attendu, 0));
    }
}

/// **Une forme que l'un ne connaît pas survit à ses gestes** : Alice, à jour, la pose ; Bob, qui ne la connaît pas, corrige le texte
/// ou éteint le halo au même moment.
#[test]
fn contour_708_une_forme_inconnue_survit_au_partage() {
    let depart = Annotation::text("t", 0.0, 0.0, "Bonjour");
    let demain = champ("contour", 0, "une-forme-de-demain");
    let alice = change(&depart, |a| {
        *a.reserve_mut() = Reserve::de(vec![demain.clone()]);
    });
    let recrit = change(&depart, |a| ecrire(a, "Bonsoir"));
    let eteint = change(&depart, |a| a.poser_le_halo(false));
    for bob in [&recrit, &eteint] {
        for (premier, second) in [(&alice, bob), (bob, &alice)] {
            let (fondu, pris) = Annotation::fondre(premier, &depart, second);
            assert!(fondu.reserve().champs().contains(&demain));
            assert!(pris.is_empty(), "personne n'a rien perdu : {pris:?}");
        }
    }
}

/// La hauteur d'un texte et le bout d'une flèche accrochée, chaque machine les mesure : ils ne font rien partir.
#[test]
fn reserve_1_ce_que_chaque_machine_mesure_n_est_pas_sa_place() {
    let a = decrit("t", 0.0, "Bonjour");
    let mesure = change(&a, |a| {
        if let Annotation::Text { height, .. } = a {
            *height = Some(480.0);
        }
    });
    assert!(a.meme_place(&mesure) && a.meme_contenu(&mesure));
    let mut f = Annotation::arrow("f", 0.0, 0.0, 9.0, 9.0);
    let deplacee = change(&f, |f| f.translate(5.0, 5.0));
    assert!(!f.meme_place(&deplacee), "libre, elle est où on l'a mise");
    let tenir = |f: &mut Annotation| {
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = f
        {
            (*source_id, *target_id) = (Some("a".into()), Some("b".into()));
        }
    };
    tenir(&mut f);
    let deplacee = change(&deplacee, tenir);
    assert!(f.meme_place(&deplacee));
}

/// **Un déplacement ne sait rien de ce qu'un autre écrivait** : appliqué chez celui qui vient de décrire le nœud, il emporte la
/// capture. Et l'inverse d'un déplacement la rend, là où elle était vraie — pas ailleurs.
#[test]
fn reserve_1_un_deplacement_recu_ote_la_capture_et_son_inverse_la_rend() {
    let mut p = Project::new("p");
    p.boards[0].annotations = vec![decrit("autre", 9.0, "mot"), decrit("t", 0.0, "Bonjour")];
    let geste = GestePartage {
        editions: vec![EditionPartagee::Deplacement(Deplacement {
            board: T.into(),
            delta: (10.0, 0.0),
            images: Vec::new(),
            annotations: vec!["t".into()],
            bouts: Vec::new(),
            folders: Vec::new(),
        })],
    };
    let depart = p.clone();
    let realisee = geste.appliquer(&mut p).realisee;
    assert_eq!(noms(&p.boards[0].annotations[1]), ["seul", "traduction"]);
    assert_eq!(p.boards[0].annotations[0], depart.boards[0].annotations[0]);
    // Le retour, par le nom.
    let retour = realisee.a_partager(&p).inverse();
    let mut rendu = p.clone();
    let _ = retour.appliquer(&mut rendu);
    assert_eq!(rendu, depart, "la capture revient avec la place");
    // Un autre l'a déplacé entre-temps : elle ne serait plus vraie.
    p.boards[0].annotations[1].translate(500.0, 0.0);
    let _ = retour.appliquer(&mut p);
    assert_eq!(mensonge(&p), None);
    assert_eq!(noms(&p.boards[0].annotations[1]), ["seul", "traduction"]);
}

/// **Un rideau personnel ne fait rien partir** : Alice en a un que Bob ne voit pas, et ce que Bob écrit dans la membrane reste
/// chez les deux.
#[test]
fn reserve_1_un_rideau_que_l_autre_ne_voit_pas_ne_change_rien() {
    let chez_bob = Annotation::membrane("m", 0.0, 0.0, 90.0, 90.0);
    let alice = CurtainOwner {
        id: "alice".into(),
        name: "Alice".into(),
        color: "#fff".into(),
    };
    let rideau = create_curtain("c", alice, 0);
    let chez_alice = change(&chez_bob, |a| {
        if let Annotation::Membrane { curtains, .. } = a {
            curtains.push(rideau);
        }
    });
    let ecrit = change(&chez_bob, decrire);
    let (fondu, _) = Annotation::fondre(&chez_alice, &chez_bob, &ecrit);
    assert_eq!(noms(&fondu), ["capture", "seul", "traduction"]);
}

// ── Le geste qui se referme ─────────────────────────────────────────────────

/// **Un déplacement garde les rangs de son moment** : ce que le geste pose ou retire ensuite ne le fait pas viser un voisin.
#[test]
fn reserve_1_les_rangs_d_un_deplacement_suivent_ce_qui_vient_apres() {
    let mut p = Project::new("p");
    let note = |id: &str| decrit(id, 0.0, id);
    p.boards[0].annotations = ["m", "a", "b", "c"].map(note).to_vec();
    let edition = |slot| Edit::Annotation {
        board: T.into(),
        slot,
    };
    let edits = vec![
        Edit::Translation {
            board: T.into(),
            delta: (5.0, 0.0),
            images: Vec::new(),
            annotations: vec![1, 2],
            folders: Vec::new(),
            bouts: Vec::new(),
        },
        edition(Slot::removed(0, note("m"))),
        edition(Slot::inserted(0, note("neuf"))),
        edition(Slot::inserted(0, note("neuf2"))),
    ];
    for e in &edits {
        assert!(e.apply(&mut p));
    }
    let touches: Vec<(usize, usize)> = (perimes::<Annotation>(&edits, &p).into_iter())
        .map(|(b, rang, _)| (b, rang))
        .collect();
    // « neuf2 », « neuf », « a », « b », « c ».
    assert_eq!(touches, [(0, 2), (0, 3)]);
    assert!(perimes::<BoardImage>(&edits, &p).is_empty());
}
