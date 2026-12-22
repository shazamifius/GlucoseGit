//! 🐞 221 — un dépôt dit ce que ses fichiers ont perdu ou changé, et ne perd rien en silence.

use crate::app::GlucoseApp;
use glucose_core::file_kind::INLINE_MAX_BYTES;
use glucose_core::types::Annotation;

/// Dépose ces fichiers : ce que Glucose dit, et le texte de chaque carte.
fn deposer(essai: &str, fichiers: &[(&str, &[u8])]) -> (String, Vec<String>) {
    let d = std::env::temp_dir().join(format!("glucose-221-{essai}-{}", std::process::id()));
    std::fs::create_dir_all(&d).expect("un dossier");
    let chemins: Vec<_> = (fichiers.iter())
        .map(|(nom, octets)| {
            let c = d.join(nom);
            std::fs::write(&c, octets).expect("écrit");
            c
        })
        .collect();
    let mut app = GlucoseApp::new();
    let avant = app.store.active_board().map_or(0, |b| b.annotations.len());
    app.drop_files(&chemins);
    let _ = std::fs::remove_dir_all(&d);
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    let board = app.store.active_board().expect("un tableau");
    let textes = board
        .annotations
        .iter()
        .skip(avant)
        .filter_map(|a| match a {
            Annotation::Text { text, .. } => Some(text.clone()),
            _ => None,
        });
    (dit.unwrap_or_default(), textes.collect())
}

#[test]
fn bug_221_le_depot_dit_l_encodage_et_garde_les_accents() {
    let (dit, textes) = deposer("mel", &[("a.mel", b"// \xe9t\xe9")]);
    assert_eq!(dit, "1 élément posé", "il ressort au bit près");
    assert_eq!(textes, ["### a.mel\n\n```mel windows-1252\n// été\n```"]);
    let (dit, _) = deposer("md", &[("a.md", b"\xe9t\xe9")]);
    assert_eq!(
        dit,
        "1 élément posé — « a.md » était en windows-1252 : il ressortira en UTF-8"
    );

    let (dit, _) = deposer("py", &[("a.py", b"# coding: latin-1\n# \xe9")]);
    assert_eq!(dit, "1 élément posé", "il ressort tel quel : rien à dire");

    let (dit, _) = deposer(
        "deux",
        &[("a.md", b"\xe9"), ("b.py", b"# coding: gbk\n\xe9")],
    );
    assert_eq!(
        dit,
        "2 éléments posés — « a.md » était en windows-1252 : il ressortira en UTF-8 (+ 1)"
    );
    let (dit, _) = deposer("inconnu", &[("b.py", b"# coding: gbk\n\xe9")]);
    assert!(dit.contains("« b.py » est en gbk"), "{dit}");
}

/// Trop long, il le dit au dépôt et sous son titre ; et la coupe compte les octets du fichier, pas ceux de l'UTF-8.
#[test]
fn bug_221_une_coupe_se_dit() {
    let (dit, textes) = deposer("long", &[("a.txt", &vec![b'a'; INLINE_MAX_BYTES + 1])]);
    assert!(dit.contains("trop long : seul son début est posé"), "{dit}");
    assert!(textes[0].starts_with("### a.txt\n\n_(tronqué à "));

    let (dit, textes) = deposer("juste", &[("a.txt", &vec![0xE9; INLINE_MAX_BYTES])]);
    assert!(!dit.contains("trop long"), "{dit}");
    assert_eq!(textes[0].matches('é').count(), INLINE_MAX_BYTES);
}
