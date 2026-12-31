use super::*;
use crate::renderer::Renderer;
use glucose_core::persist::histoire::Auteur;

fn ecrit(par: &[&str], autres: &[Auteur]) -> Provenance {
    Provenance {
        par: par.iter().map(|m| m.to_string()).collect(),
        autres: autres.iter().map(|a| (a.clone(), 1)).collect(),
        ..Default::default()
    }
}

/// La lumière de ce texte, avec ces mains, cette couleur choisie, et désigné ou non.
fn lumiere(p: Option<Provenance>, couleur: Option<&str>, designe: f32) -> [f32; 3] {
    let (store, renderer) = (Store::new("qui"), Renderer::new());
    let mut texte = Annotation::text("t", 0.0, 0.0, "mot");
    if let Annotation::Text { color, .. } = &mut texte {
        *color = couleur.map(str::to_string);
    }
    let mains: HashMap<String, Provenance> = p.map(|p| ("t".to_string(), p)).into_iter().collect();
    let designees = [("t".to_string(), designe)];
    let lecture = Lecture {
        kit: renderer.kit(),
        store: &store,
        eclairages: &[],
        designees: &designees,
        ecrits: Some(&mains),
        jours: &jours::Jours::default(),
    };
    teinte_de(&texte, &lecture)
}

fn somme(l: [f32; 3]) -> f32 {
    l.iter().sum()
}

/// La première main compte, et ce qu'elle est se lit dans l'histoire : jamais dans son nom.
#[test]
fn lumiere_675_la_premiere_main_donne_sa_couleur() {
    let ia = Auteur::d_un_agent("proteo");
    let mots = ia.en_mots().expect("une IA a des mots");
    let quelqu_un = lumiere(Some(ecrit(&["humain"], &[])), None, 0.0);
    let une_ia = lumiere(Some(ecrit(&[&mots], std::slice::from_ref(&ia))), None, 0.0);
    assert!(quelqu_un[0] > quelqu_un[2] * 1.5, "chaude : {quelqu_un:?}");
    assert!(une_ia[2] > une_ia[0] * 1.5, "froide : {une_ia:?}");
    assert!(
        somme(quelqu_un) > 2.0 * somme(une_ia),
        "sans la couleur aussi"
    );

    let relu = lumiere(Some(ecrit(&["humain", &mots], &[ia])), None, 0.0);
    assert_eq!(relu, quelqu_un, "une IA qui corrige ne prend pas la place");
    let invite = Auteur::d_un_participant("marque", &mots);
    let invite = lumiere(Some(ecrit(&[&mots], &[invite])), None, 0.0);
    assert_eq!(invite, quelqu_un, "un invité qui se nomme comme elle");
    let personne = lumiere(None, None, 0.0);
    assert!(
        personne != quelqu_un && personne != une_ia,
        "rien ne le dit"
    );
}

/// Une couleur choisie reste la sienne, qui que ce soit ; désigné, un texte éclaire davantage.
#[test]
fn lumiere_675_une_couleur_choisie_reste_et_un_texte_designe_tranche() {
    let ia = Auteur::d_un_agent("proteo");
    let mots = ia.en_mots().expect("une IA a des mots");
    let elle = || Some(ecrit(&[&mots], std::slice::from_ref(&ia)));
    let rose = lumiere(elle(), Some("#f472b6"), 0.0);
    assert_eq!(rose, lumiere(None, Some("#f472b6"), 0.0));
    assert!(rose[0] > rose[1] * 2.0, "rose : {rose:?}");
    let (repos, designe) = (lumiere(elle(), None, 0.0), lumiere(elle(), None, 1.0));
    assert!(
        somme(designe) > 2.0 * somme(repos),
        "{repos:?}, {designe:?}"
    );
}

/// Un trait n'éclaire pas, un papier sombre presque pas, une ligne de son encre : la moitié d'encre, la moitié de lumière.
#[test]
fn lumiere_675_une_barre_eclaire_de_ce_qu_elle_a_de_clair() {
    use glucose_core::membrane_forme::Arrondi;
    let barre = |couleur: [f32; 4], demi: f32| Primitive {
        genre: Genre::Arrondi {
            forme: Arrondi::nouveau(0.0, 0.0, 100.0, 20.0, 0.0),
            demi,
        },
        couleur,
        rogne: crate::present::formes_gpu::PARTOUT,
    };
    let formes = [
        barre([0.2, 0.2, 0.2, 0.2], 0.0),
        barre([0.1, 0.1, 0.1, 0.1], 0.0),
        barre([0.05, 0.05, 0.05, 1.0], 0.0),
        barre([1.0, 1.0, 1.0, 1.0], 1.0),
    ];
    let encres: Vec<Encre> = de_ces_formes(&formes, [1.0; 3], None).collect();
    assert_eq!(encres.len(), 3, "le trait n'éclaire pas");
    let l = |i: usize| encres[i].lumiere[0];
    assert!((l(0) - 0.2).abs() < 1e-3, "{}", l(0));
    assert!((l(0) / l(1) - 2.0).abs() < 1e-3);
    assert!(l(2) < 0.01, "le papier : {}", l(2));
}

/// **La force dit quand, pas la couleur** (fiche 684) : nu, un texte bleu nuit ou rose éclaire autant, à son âge, qu'un texte ordinaire.
#[test]
fn lumiere_684_une_encre_choisie_eclaire_autant_que_celle_du_theme() {
    let (store, mut renderer) = (Store::new("encre"), Renderer::new());
    renderer.theme.texte_nu = true;
    renderer.theme.lumiere_de_loin = true;
    let lecture = Lecture {
        kit: renderer.kit(),
        store: &store,
        eclairages: &[],
        designees: &[],
        ecrits: None,
        jours: &jours::Jours::default(),
    };
    // La clarté de tout ce que ses lignes éclairent.
    let rendu = |couleur: Option<&str>| {
        let mut texte = Annotation::text("t", 0.0, 0.0, "des mots");
        if let Annotation::Text { color, .. } = &mut texte {
            *color = couleur.map(str::to_string);
        }
        let encres = releve::relever(&[(0, &texte)], (0.0, 0.0), &lecture).encres;
        let clair = |[r, v, b]: [f32; 3]| 0.2126 * r + 0.7152 * v + 0.0722 * b;
        encres.iter().map(|e| clair(e.lumiere)).sum::<f32>()
    };
    let ordinaire = rendu(None);
    assert!(ordinaire > 0.0, "des mots éclairent");
    for couleur in ["#f472b6", "#1e3a8a", "#ef4444", "#fde047", "#000000"] {
        let elle = rendu(Some(couleur));
        assert!(
            (elle / ordinaire - 1.0).abs() < 0.01,
            "{couleur} : {elle} au lieu de {ordinaire}"
        );
    }
}
