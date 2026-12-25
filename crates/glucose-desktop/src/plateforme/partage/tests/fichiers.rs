//! Des fichiers partagés, ou pris par « Ajouter des fichiers… » : treize d'un coup, ce qui ne se lit pas, leurs noms.

use super::*;
use crate::app::GlucoseApp;
use glucose_core::types::Annotation;

/// Un dossier de copies à soi, retiré quand l'épreuve finit.
struct Copies(PathBuf);

impl Copies {
    fn nouvelles(nom: &str) -> Self {
        let d = std::env::temp_dir().join(format!("glucose-fichiers-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Self(d)
    }

    fn noms(&self) -> Vec<String> {
        let mut noms: Vec<String> = std::fs::read_dir(&self.0)
            .map(|d| {
                d.flatten()
                    .map(|f| f.file_name().to_string_lossy().into())
                    .collect()
            })
            .unwrap_or_default();
        noms.sort();
        noms
    }

    /// Le téléphone : ce qu'il reçoit se copie dans ce dossier.
    fn application(&self) -> GlucoseApp {
        let mut app = application();
        app.depot.telechargements = Some(self.0.clone());
        app.depot.recues = Some(self.0.clone());
        app
    }

    fn partage(&self, fichiers: &[(&str, &[u8])]) -> Partage {
        let mut partage = Partage::default();
        for (nom, octets) in fichiers {
            let ouvert = Some((Cursor::new(octets.to_vec()), 0, None));
            partage.ajouter_dans(ouvert, Some(nom), Some(&self.0));
        }
        partage
    }
}

impl Drop for Copies {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Le titre de chaque carte, et la membrane qui la porte.
fn cartes(app: &GlucoseApp) -> Vec<(String, Option<String>)> {
    let b = app.store.active_board().expect("ici");
    (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Text { text, .. } => {
                let titre = text.lines().next().unwrap_or_default();
                Some((titre.to_string(), a.membrane_id().map(str::to_string)))
            }
            _ => None,
        })
        .collect()
}

fn membranes(app: &GlucoseApp) -> Vec<(String, Option<String>)> {
    let b = app.store.active_board().expect("ici");
    (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Membrane { text, .. } => Some((a.id().to_string(), text.clone())),
            _ => None,
        })
        .collect()
}

/// **Treize fichiers partagés se posent tous**, à leur nom, rangés sans se couvrir dans une membrane, et un seul `Ctrl+Z`
/// les retire.
#[test]
fn partage_309_treize_fichiers_se_posent_ranges_en_un_geste() {
    let copies = Copies::nouvelles("treize");
    let mut app = copies.application();
    let noms: Vec<String> = (0..13)
        .map(|i| match i % 2 {
            0 => format!("Défaut {i}.md"),
            _ => format!("{i}-correctif.patch"),
        })
        .collect();
    let lots: Vec<(&str, &[u8])> = noms
        .iter()
        .map(|n| (n.as_str(), &b"- un\n+ deux\n"[..]))
        .collect();
    partager(&mut app, copies.partage(&lots));
    let posees = cartes(&app);
    let voulus: Vec<String> = noms.iter().map(|n| format!("### {n}")).collect();
    let titres: Vec<String> = posees.iter().map(|(t, _)| t.clone()).collect();
    assert_eq!(titres, voulus);
    let [(membrane, titre)] = &membranes(&app)[..] else {
        panic!("une membrane, une seule");
    };
    assert_eq!(titre.as_deref(), Some(ENSEMBLE));
    assert!(posees.iter().all(|(_, m)| m.as_ref() == Some(membrane)));
    let b = app.store.active_board().expect("ici");
    let boites: Vec<_> = (b.annotations.iter())
        .filter(|a| matches!(a, Annotation::Text { .. }))
        .filter_map(Annotation::rect)
        .collect();
    for (i, a) in boites.iter().enumerate() {
        for c in &boites[i + 1..] {
            let couvre = a.left < c.left + c.width
                && c.left < a.left + a.width
                && a.top < c.top + c.height
                && c.top < a.top + a.height;
            assert!(!couvre, "{a:?} couvre {c:?}");
        }
    }
    assert_eq!(message(&app).as_deref(), Some("13 éléments posés"));
    assert!(app.store.undo());
    assert!(cartes(&app).is_empty() && membranes(&app).is_empty());
    assert!(!app.store.undo(), "un seul geste");
}

/// **Un correctif se lit** : dans un bloc de son langage, sans que rien ne s'y perde.
#[test]
fn partage_309_un_correctif_se_pose_dans_son_bloc() {
    let copies = Copies::nouvelles("patch");
    let mut app = copies.application();
    let correctif = "--- a/x.md\n+++ b/x.md\n@@ -1 +1 @@\n ```\n-avant\n+après";
    partager(
        &mut app,
        copies.partage(&[("x.patch", correctif.as_bytes())]),
    );
    let b = app.store.active_board().expect("ici");
    let Some(Annotation::Text { text, .. }) = b.annotations.first() else {
        panic!("une carte");
    };
    assert_eq!(text, &format!("### x.patch\n\n```diff\n{correctif}\n```"));
    assert!(
        membranes(&app).is_empty(),
        "un seul fichier n'a rien à ranger"
    );
}

/// **Ce que Glucose ne lit pas se dit, par son nom**, et n'y laisse ni tuile ni copie ; le reste se pose.
#[test]
fn partage_309_un_fichier_qui_ne_se_lit_pas_se_nomme() {
    let copies = Copies::nouvelles("refus");
    let mut app = copies.application();
    let lots: [(&str, &[u8]); 3] = [
        ("note.md", b"bonjour"),
        ("archive.zip", b"PK\x03\x04 et la suite"),
        ("plan.dwg", b"AC1032 et la suite"),
    ];
    partager(&mut app, copies.partage(&lots));
    assert_eq!(cartes(&app).len(), 1);
    let b = app.store.active_board().expect("ici");
    assert_eq!(
        b.annotations.len(),
        1,
        "ni tuile, ni membrane pour une seule carte"
    );
    assert_eq!(copies.noms(), ["note.md"]);
    let dit = message(&app).expect("un compte-rendu");
    assert!(
        dit.starts_with("1 élément posé, 2 illisibles — « "),
        "{dit}"
    );
    assert!(
        dit.contains("« plan.dwg » n'est ni un texte") && dit.ends_with("(+ 1)"),
        "{dit}"
    );
}

/// **Une image que Glucose ne décode pas garde son nom** : le refus le dit.
#[test]
fn partage_309_une_image_qui_ne_se_decode_pas_se_nomme() {
    let copies = Copies::nouvelles("exr");
    let mut app = copies.application();
    let exr = b"v/1\x01\x02\0\0\0channels";
    partager(&mut app, copies.partage(&[("plan.exr", exr)]));
    let dit = message(&app).expect("un compte-rendu");
    assert!(dit.contains("« plan.exr » n'est ni"), "{dit}");
    assert!(copies.noms().is_empty(), "sa copie se retire");
}

/// **Un refus reste jusqu'au geste suivant** ; ce qui est entier ne fait que passer.
#[test]
fn partage_309_un_refus_attend_d_etre_lu() {
    use crate::ui::toast::Vie;
    let copies = Copies::nouvelles("lu");
    let mut app = copies.application();
    let vie = |app: &crate::app::GlucoseApp| app.ui.current_toast.as_ref().map(|t| t.vie);
    partager(&mut app, copies.partage(&[("a.md", b"bonjour")]));
    assert!(matches!(vie(&app), Some(Vie::Passe(_))));
    partager(
        &mut app,
        copies.partage(&[("a.zip", b"PK\x03\x04 et la suite")]),
    );
    assert_eq!(vie(&app), Some(Vie::JusquAuGeste));
}

/// **Un fichier que le système n'ouvre pas, ou vide, se nomme aussi.**
#[test]
fn partage_309_un_fichier_qui_ne_s_ouvre_pas_se_nomme() {
    let copies = Copies::nouvelles("ferme");
    let mut app = copies.application();
    let mut partage = copies.partage(&[("note.md", b"bonjour"), ("vide.md", b"")]);
    partage.ajouter_dans(
        None::<(Cursor<Vec<u8>>, u64, Option<u64>)>,
        Some("loin.md"),
        Some(&copies.0),
    );
    partager(&mut app, partage);
    assert_eq!(
        message(&app).as_deref(),
        Some("1 élément posé, 2 illisibles — « vide.md » n'a pas pu être lu (+ 1)")
    );
    assert_eq!(
        copies.noms(),
        ["note.md"],
        "un fichier vide ne laisse pas de copie"
    );
}

/// **Hors du téléphone, rien ne change** : un fichier inconnu reste une tuile qui y mène, et le sien ne s'efface pas.
#[test]
fn partage_309_sur_un_bureau_un_fichier_inconnu_reste_une_tuile() {
    let copies = Copies::nouvelles("bureau");
    let mut app = copies.application();
    app.depot.recues = None;
    partager(&mut app, copies.partage(&[("archive.zip", b"PK\x03\x04")]));
    let b = app.store.active_board().expect("ici");
    assert!(matches!(b.annotations[..], [Annotation::Sticky { .. }]));
    assert_eq!(copies.noms(), ["archive.zip"]);
}

/// **Deux photos se posent comme avant**, sans membrane ; avec un texte, elles s'y rangent.
#[test]
fn partage_309_des_photos_seules_ne_se_rangent_pas() {
    let copies = Copies::nouvelles("photos");
    let photo = png();
    let mut app = copies.application();
    partager(
        &mut app,
        copies.partage(&[("a.png", &photo), ("b.png", &photo)]),
    );
    assert!(membranes(&app).is_empty() && copies.noms().is_empty());
    let mut app = copies.application();
    partager(
        &mut app,
        copies.partage(&[("a.png", &photo), ("b.md", b"mot")]),
    );
    let b = app.store.active_board().expect("ici");
    assert!(b.images[0].membrane_id.is_some());
    assert_eq!(membranes(&app).len(), 1);
}

/// **Collés, des fichiers se posent où l'on colle** : aucune membrane ne les emmène ailleurs.
#[test]
fn partage_309_un_collage_garde_son_point() {
    let copies = Copies::nouvelles("colle");
    let partage = Partage {
        ou: Some((5.0, 6.0)),
        ..copies.partage(&[("a.md", b"un"), ("b.md", b"deux")])
    };
    let Route::Poser(moisson) = router(partage) else {
        panic!("des fichiers se posent");
    };
    assert_eq!((moisson.ensemble, moisson.ou), (None, Some((5.0, 6.0))));
}

/// **Un fichier qui n'est pas une image se copie, jusqu'à la borne** : il ne passe pas par la mémoire, et un fournisseur
/// sans fin ne remplit pas le téléphone.
#[test]
fn partage_309_un_autre_fichier_se_copie_jusqu_a_la_borne() {
    let copies = Copies::nouvelles("borne");
    let lire_un = |zeros: u64| {
        let lourd = video::Source {
            tete: b"rien de connu".to_vec(),
            zeros,
            echoue: false,
        };
        lire(
            lourd,
            (0, None),
            Some(&copies.0),
            Some("journal.log"),
            OCTETS_MAX,
        )
    };
    let plein = OCTETS_MAX as u64 - 13;
    assert!(
        matches!(lire_un(plein), Some(Lu::Fichier(_))),
        "la borne passe"
    );
    assert_eq!(copies.noms(), ["journal.log"]);
    assert_eq!(lire_un(plein + 1), None, "un octet de plus, non");
    assert_eq!(copies.noms(), ["journal.log"], "et rien ne reste");
}

/// **Le nom se garde, assaini** : rien qui remonte d'un dossier ; trop long, il se coupe avant son extension.
#[test]
fn partage_309_le_nom_se_garde_et_s_assainit() {
    let garde = |n: &str| nom_garde(Some(n));
    assert_eq!(garde("Défauts non corrigés.md"), "Défauts non corrigés.md");
    assert_eq!(garde("../../etc/passwd.md"), "passwd.md");
    assert_eq!(garde(".gitattributes"), ".gitattributes");
    assert_eq!(garde("LICENSE"), "LICENSE");
    assert_eq!(garde("   "), NOM);
    assert_eq!(nom_garde(None), NOM);
    for long in [
        format!("{}.patch", "é".repeat(300)),
        format!("a.{}", "b".repeat(300)),
    ] {
        let coupe = garde(&long);
        assert!(coupe.len() + " (99999)".len() <= 255, "{}", coupe.len());
    }
    assert!(garde(&format!("{}.patch", "é".repeat(300))).ends_with("é.patch"));
}
