//! **Ce qui voyageait en un bloc** (🐞 385) : deux personnes changent au même moment deux choses du même objet, et les deux restent, chez
//! les deux, qui que la salle numérote le premier.

use super::super::tests::{depart, Salle};
use crate::store::domains::DomainPatch;
use crate::store::journal::par_propriete::{Lecture, ParPropriete};
use crate::store::storyboard::Texte;
use crate::store::Store;
use crate::types::{Annotation, Domain, Grille, Numerotation, Preset, Reglage, StoryboardPanel};

const T: &str = "main";

/// Un storyboard, un texte, une photo (« a »), et deux domaines, chez Alice et Bob.
fn scene() -> (Salle, [Store; 2]) {
    let (mut salle, mut alice, bob) = depart();
    alice.poser_le_storyboard(T, Grille::default(), (5000.0, 0.0));
    let sb = le_sb(&alice);
    for nom in ["Lumière", "Son"] {
        alice.ajouter_un_champ((T, &sb), nom);
    }
    alice.add_annotation(T, Annotation::text("t", 0.0, 900.0, "un texte"));
    for id in ["eau", "feu", "air"] {
        let domaine = Domain {
            id: id.into(),
            name: id.into(),
            color: "#60a5fa".into(),
            icon: String::new(),
            defini_a: 0,
        };
        alice.try_add_domain(domaine).expect("un nom libre");
    }
    for noeud in ["t", "a"] {
        let pose = alice.try_assign_domain_to_node(T, noeud, "air", 0.5);
        assert!(pose.is_ok());
    }
    let mut tous = [alice, bob];
    finir(&mut salle, &mut tous);
    (salle, tous)
}

fn finir(salle: &mut Salle, tous: &mut [Store; 2]) {
    for _ in 0..2 {
        tous.iter_mut().for_each(|s| salle.poster(s));
        tous.iter_mut().for_each(|s| drop(salle.livrer(s)));
    }
    let [a, b] = tous.each_ref().map(|s| &s.project);
    assert_eq!((&a.boards, &a.domains), (&b.boards, &b.domains));
}

/// Ces deux gestes au même moment, dans les deux ordres : `juste` le dit du document fini.
fn au_meme_moment(gestes: [&dyn Fn(&mut Store); 2], juste: &dyn Fn(&Store)) {
    for premier in [0, 1] {
        let (mut salle, mut tous) = scene();
        gestes[premier](&mut tous[0]);
        gestes[1 - premier](&mut tous[1]);
        finir(&mut salle, &mut tous);
        juste(&tous[0]);
    }
}

fn le_sb(s: &Store) -> String {
    s.storyboards(T)[0].id.clone()
}

fn premiere(s: &Store) -> StoryboardPanel {
    s.toutes_les_cases(T)[0].clone()
}

#[test]
fn bloc_385_deux_domaines_sur_le_meme_noeud() {
    for noeud in ["t", "a"] {
        let poser = |id: &'static str| {
            move |s: &mut Store| drop(s.try_assign_domain_to_node(T, noeud, id, 0.8))
        };
        let oter = |s: &mut Store| drop(s.try_unassign_domain_from_node(T, noeud, "air"));
        let portes = |s: &Store| {
            let portes = s.node_domains(T, noeud).expect("là");
            let mut noms: Vec<_> = portes.iter().map(|d| d.domain_id.clone()).collect();
            noms.sort();
            noms
        };
        au_meme_moment([&poser("eau"), &poser("feu")], &|s| {
            assert_eq!(portes(s), ["air", "eau", "feu"], "{noeud}");
        });
        au_meme_moment([&poser("eau"), &oter], &|s| {
            assert_eq!(portes(s), ["eau"], "{noeud}");
        });
    }
}

#[test]
fn bloc_385_le_nom_et_la_couleur_d_un_domaine() {
    let nommer =
        |s: &mut Store| drop(s.try_update_domain("eau", DomainPatch::new().with_name("H2O")));
    let colorer =
        |s: &mut Store| drop(s.try_update_domain("eau", DomainPatch::new().with_color("#ff0000")));
    au_meme_moment([&nommer, &colorer], &|s| {
        let d = s.domain("eau").expect("là");
        assert_eq!((d.name.as_str(), d.color.as_str()), ("H2O", "#ff0000"));
    });
}

/// Aucun geste ne change encore que le nom d'un modèle : le reste se joue sur la loi elle-même.
#[test]
fn bloc_385_le_nom_et_la_description_d_un_modele() {
    let avant = Preset {
        id: "m".into(),
        name: "Trois colonnes".into(),
        description: String::new(),
        slots: Vec::new(),
        is_builtin: false,
        created_at: 1,
    };
    let (mut nomme, mut decrit) = (avant.clone(), avant.clone());
    nomme.name = "Trois actes".into();
    decrit.description = "le début, le milieu, la fin".into();
    let mut les_deux = nomme.clone();
    les_deux.description.clone_from(&decrit.description);
    for [premier, second] in [[&nomme, &decrit], [&decrit, &nomme]] {
        assert_eq!(Preset::fondre(premier, &avant, second).0, les_deux);
    }
}

#[test]
fn bloc_385_deux_reglages_du_meme_storyboard() {
    let durer = |s: &mut Store| s.regler_la_duree_du_storyboard((T, &le_sb(s)), 777);
    let compter = |s: &mut Store| {
        let reglage = Reglage::Numerotation(Numerotation::Sequence);
        s.regler_le_storyboard((T, &le_sb(s)), reglage);
    };
    au_meme_moment([&durer, &compter], &|s| {
        let sb = &s.storyboards(T)[0];
        assert_eq!(
            (sb.duree_ms, sb.numerotation),
            (777, Numerotation::Sequence)
        );
    });
}

#[test]
fn bloc_385_chaque_texte_d_une_case() {
    let ecrire = |champ: Texte, mot: &'static str| {
        move |s: &mut Store| s.ecrire_dans_la_case(T, &premiere(s).id, champ, mot)
    };
    let textes = |s: &Store| premiere(s).textes;
    au_meme_moment(
        [
            &ecrire(Texte::Champ(0), "aube"),
            &ecrire(Texte::Champ(1), "vent"),
        ],
        &|s| assert_eq!(textes(s), ["aube", "vent"]),
    );
    au_meme_moment(
        [
            &ecrire(Texte::Description, "il entre"),
            &ecrire(Texte::Champ(1), "vent"),
        ],
        &|s| {
            assert_eq!(
                (premiere(s).description, textes(s)),
                ("il entre".into(), vec![String::new(), "vent".into()])
            )
        },
    );
    // Effacé, il ne laisse aucun vide au bout.
    let (mut salle, mut tous) = scene();
    ecrire(Texte::Champ(1), "vent")(&mut tous[0]);
    finir(&mut salle, &mut tous);
    ecrire(Texte::Champ(1), "")(&mut tous[0]);
    ecrire(Texte::Champ(0), "aube")(&mut tous[1]);
    finir(&mut salle, &mut tous);
    assert_eq!(textes(&tous[0]), ["aube"]);
}

/// **Une version d'avant les lisait en un bloc**, et son fichier se relit ainsi : le dernier geste emporte ce qu'un autre y avait mis.
#[test]
fn bloc_385_un_fichier_d_avant_se_relit_en_blocs() {
    fn lu<T: ParPropriete + std::fmt::Debug>(present: &T, avant: &T, apres: &T) {
        assert_ne!(T::lire(Lecture::ParChamp, present, avant, apres).0, *apres);
        let (en_blocs, _) = T::lire(Lecture::EnBlocs, present, avant, apres);
        assert_eq!(en_blocs, *apres);
    }
    let (_, [avant, _]) = scene();
    let apres_le_geste = |geste: &dyn Fn(&mut Store)| {
        let (_, [mut s, _]) = scene();
        geste(&mut s);
        s
    };
    let un = apres_le_geste(&|s| {
        drop(s.try_assign_domain_to_node(T, "t", "eau", 0.8));
        drop(s.try_assign_domain_to_node(T, "a", "eau", 0.8));
        drop(s.try_update_domain("eau", DomainPatch::new().with_name("H2O")));
        s.regler_la_duree_du_storyboard((T, &le_sb(s)), 777);
        s.ecrire_dans_la_case(T, &premiere(s).id, Texte::Description, "un mot");
    });
    let autre = apres_le_geste(&|s| {
        drop(s.try_assign_domain_to_node(T, "t", "feu", 0.8));
        drop(s.try_assign_domain_to_node(T, "a", "feu", 0.8));
        drop(s.try_update_domain("eau", DomainPatch::new().with_color("#ff0000")));
        let reglage = Reglage::Numerotation(Numerotation::Sequence);
        s.regler_le_storyboard((T, &le_sb(s)), reglage);
        s.regler_la_duree(T, &premiere(s).id, Some(5));
    });
    let note = |s: &Store| s.project.boards[0].annotation("t").cloned().expect("là");
    lu(&note(&un), &note(&avant), &note(&autre));
    let photo = |s: &Store| s.image(T, "a").cloned().expect("là");
    lu(&photo(&un), &photo(&avant), &photo(&autre));
    let domaine = |s: &Store| s.domain("eau").cloned().expect("là");
    lu(&domaine(&un), &domaine(&avant), &domaine(&autre));
    let planches = |s: &Store| s.storyboards(T)[0].clone();
    lu(&planches(&un), &planches(&avant), &planches(&autre));
    lu(&premiere(&un), &premiere(&avant), &premiere(&autre));
}
