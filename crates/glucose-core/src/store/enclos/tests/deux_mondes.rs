//! **Deux mondes** : le même document, avec et sans ce qui est caché. Les mêmes gestes d'une IA y
//! donnent les mêmes petits documents, les mêmes réponses, les mêmes refus. C'est plus fort que de
//! chercher un secret dans une réponse : un compte, un ordre, une phrase d'erreur s'y voient aussi. Seul
//! « plus de place » a le droit de différer : un voisin est là, ou il n'y est pas.

use super::*;
use crate::store::order::StackMove;
use crate::types::MembraneCurtain;

struct Hasard(u64);

impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }
}

/// Un geste, dit en entier : le même se rejoue dans les deux mondes.
#[derive(Debug, Clone)]
enum Geste {
    Poser(String, (f64, f64), Option<String>),
    Papier(String, (f64, f64)),
    Bulle(String, (f64, f64)),
    Photo(String, (f64, f64)),
    Ecrire(String, String),
    Relier(String, String, String),
    Deplacer(String, (f64, f64)),
    Retirer(Vec<String>),
    Grouper(Vec<String>),
    Disposer(String),
    Empiler(String, bool),
}

const IDS: [&str; 16] = [
    "m",
    "a",
    "b",
    "c",
    "p",
    "n1",
    "n2",
    "n3",
    "f1",
    "f2",
    "cache-1",
    "cache-9",
    "photo-cachee",
    "fleche-cachee",
    "dossier",
    "enfant",
];

impl Geste {
    fn tirer(h: &mut Hasard) -> Self {
        let id = |h: &mut Hasard| IDS[h.sous(IDS.len())].to_string();
        let xy = |h: &mut Hasard| (h.sous(1100) as f64 - 60.0, h.sous(1100) as f64 - 60.0);
        match h.sous(14) {
            0 | 1 => Self::Poser(id(h), xy(h), Some("m".into())),
            2 => Self::Poser(id(h), xy(h), (h.sous(2) == 0).then(|| id(h))),
            3 => Self::Papier(id(h), xy(h)),
            4 => Self::Bulle(id(h), xy(h)),
            5 => Self::Photo(id(h), xy(h)),
            6 => Self::Ecrire(id(h), format!(" mot {}", h.sous(5))),
            7 => Self::Relier(format!("f{}", 1 + h.sous(3)), id(h), id(h)),
            8 | 9 => Self::Deplacer(id(h), xy(h)),
            10 => Self::Retirer(vec![id(h), id(h)]),
            11 => Self::Grouper(vec![id(h), id(h)]),
            12 => Self::Disposer(["m", "n1", "cache-1"][h.sous(3)].into()),
            _ => Self::Empiler(id(h), h.sous(2) == 0),
        }
    }

    fn faire(&self, s: &mut Store) -> Result<String, Refus> {
        let t = ICI;
        s.geste_d_agent(|s| match self {
            Self::Poser(id, xy, chez) => {
                if let Some(m) = chez {
                    s.agrandir_la_membrane_pour(t, m, Rect::new(xy.0, xy.1, 200.0, 50.0))?;
                }
                let a = poser(id, *xy, "neuf");
                s.poser_pour_un_agent(t, a, chez.as_deref())
                    .map(|()| String::new())
            }
            Self::Papier(id, (x, y)) => {
                let a = dans(Annotation::sticky(id, *x, *y, "papier"), None);
                s.poser_pour_un_agent(t, a, None).map(|()| String::new())
            }
            Self::Bulle(id, (x, y)) => {
                let a = Annotation::membrane(id, *x, *y, 260.0, 160.0);
                s.poser_pour_un_agent(t, a, None).map(|()| String::new())
            }
            Self::Photo(id, xy) => {
                let i = BoardImage {
                    src: None,
                    ..photo(id, *xy, None)
                };
                s.poser_une_photo_pour_un_agent(t, i, None)
                    .map(|()| String::new())
            }
            Self::Ecrire(id, texte) => s
                .ecrire_pour_un_agent(t, id, texte, true)
                .map(|()| String::new()),
            Self::Relier(id, a, b) => s.relier_pour_un_agent(t, lien(id, a, b)),
            Self::Deplacer(id, xy) => s
                .deplacer_pour_un_agent(t, id, *xy)
                .map(|p| format!("{p:?}")),
            Self::Retirer(ids) => {
                let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                s.retirer_pour_un_agent(t, &ids).map(|r| format!("{r:?}"))
            }
            Self::Grouper(ids) => s.grouper_pour_un_agent(t, ids),
            Self::Disposer(m) => Ok(s.disposer_en_colonnes(t, m, 1.6).to_string()),
            Self::Empiler(id, haut) => {
                s.select_image(id.clone(), false);
                s.select_annotation(id.clone(), true);
                let ou = if *haut {
                    StackMove::Front
                } else {
                    StackMove::Back
                };
                Ok(s.move_selection_in_stack(t, ou).to_string())
            }
        })
    }
}

/// Ce que l'IA apprend d'un appel : ce que l'outil a dit, ce que le juge a dit, et ce qu'elle relit.
type Appris = (Result<String, String>, Result<(), Refus>, Option<Project>);

fn appeler(s: &mut Store, g: &Geste) -> Appris {
    let mut petit = s.petit_document(&acces()).expect("sa membrane est là");
    let dit = g.faire(&mut petit.store).map_err(|r| r.to_string());
    let juge = s.rejouer_de_l_enclos(&acces(), petit);
    let relu = s.petit_document(&acces()).map(|p| p.store.project);
    (dit, juge, relu)
}

/// Tout ce que cet accès ne montre pas, flèches mises à part : elles suivent les nœuds qu'elles tiennent.
fn dehors(s: &Store) -> Project {
    let (_, visibles) = ce_qu_elle_voit(&s.project, &acces()).expect("sa membrane est là");
    let mut p = s.project.clone();
    let b = &mut p.boards[0];
    b.images.retain(|i| !visibles.contains(&i.id));
    b.annotations
        .retain(|a| !visibles.contains(a.id()) && !matches!(a, Annotation::Arrow { .. }));
    p
}

#[test]
fn enclos_1_deux_mondes_se_lisent_pareil() {
    let (mut refaits, mut refuses, mut sans_place) = (0, 0, 0);
    for graine in 0..400u64 {
        let mut h = Hasard(0x9E37_79B9_7F4A_7C15 ^ (graine * 7919 + 1));
        let (mut plein, mut seul) = (document(true), document(false));
        let autour = dehors(&plein);
        for pas in 0..14 {
            let g = Geste::tirer(&mut h);
            let (avant, seul_avant) = (plein.project.clone(), seul.clone());
            let (a, b) = (appeler(&mut plein, &g), appeler(&mut seul, &g));
            if a.1 == Err(Refus::PasDePlace) && b.1.is_ok() {
                assert_eq!(
                    plein.project, avant,
                    "{graine}.{pas} {g:?} : rien ne s'est fait"
                );
                // L'autre monde l'a fait. Le défaire ne suffit pas : son histoire garderait un nom que celui-ci n'a pas donné (549).
                seul = seul_avant;
                sans_place += 1;
                continue;
            }
            assert_eq!(a, b, "{graine}.{pas} {g:?}");
            assert_eq!(
                dehors(&plein),
                autour,
                "{graine}.{pas} {g:?} : le dehors a bougé"
            );
            match a.1 {
                Ok(()) if a.0.is_ok() && plein.project != avant => refaits += 1,
                Ok(()) => {}
                Err(_) => {
                    assert_eq!(plein.project, avant, "{graine}.{pas} {g:?} : à moitié");
                    refuses += 1;
                }
            }
        }
    }
    assert!(
        refaits > 1000 && refuses > 200 && sans_place > 5,
        "l'essai essaie : {refaits} refaits, {refuses} refusés, {sans_place} sans place"
    );
}

/// Le mot caché est partout autour — dans les champs mêmes de ses nœuds —, et nulle part dans ce qu'elle
/// lit.
#[test]
fn enclos_1_rien_de_cache_n_est_dans_le_petit_document() {
    let mut s = document(true);
    let rideau = MembraneCurtain {
        id: "cache-rideau".into(),
        owner_id: SECRET.into(),
        owner_name: SECRET.into(),
        owner_color: "#000000".into(),
        visibility: Default::default(),
        editable: Default::default(),
        collapsed_ratio: None,
        expanded_ratio: None,
        board_id: Some("enfant".into()),
        notes: Vec::new(),
        created_at: 0,
    };
    let b = &mut s.project.boards[0];
    let grande = Annotation::membrane("cache-grande", -100.0, -100.0, 3000.0, 3000.0);
    b.annotations.insert(0, grande);
    let mut portail = Annotation::arrow("cache-portail", 0.0, 0.0, 1.0, 1.0);
    for a in &mut b.annotations {
        match a {
            Annotation::Membrane {
                id,
                curtains,
                membrane_id,
                ..
            } if id == "m" => {
                curtains.push(rideau.clone());
                *membrane_id = Some("cache-grande".into());
            }
            Annotation::Text {
                id, source_file, ..
            } if id == "a" => *source_file = Some(format!("/home/{SECRET}/a.md")),
            _ => {}
        }
    }
    if let Annotation::Arrow {
        source_id,
        target_board_id,
        ..
    } = &mut portail
    {
        (*source_id, *target_board_id) = (Some("a".into()), Some("enfant".into()));
    }
    b.annotations.push(portail);
    s.selected_annotation_ids = vec!["cache-1".to_string(), "a".to_string()].into();
    assert!(format!("{:?}", s.project).matches(SECRET).count() > 11);
    let petit = s.petit_document(&acces()).expect("sa membrane est là");
    assert_eq!(petit.store.selected_annotation_ids, ["a"]);
    let dit = format!("{:?}", petit.store.project);
    for mot in [SECRET, "cache", "enfant", "dossier", "\"main\"", "Canvas"] {
        assert!(!dit.contains(mot), "« {mot} » se lit : {dit}");
    }
}
