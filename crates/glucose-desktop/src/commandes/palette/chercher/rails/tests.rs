//! Les noms des membranes dans `Ctrl+F` (fiche 270), sur le vrai `GlucoseApp` : écrits une fois, jamais
//! choisis, redits par la page qui commence au milieu, et la palette qui garde sa hauteur.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::persist::documents::MONTRES;
use crate::theme::CIBLE_DU_DOIGT;
use crate::ui::question::{placer, reponse_sous, Placee, Question, Rail, Reponse};
use glucose_core::types::Annotation;
use std::collections::BTreeSet;
use winit::keyboard::{Key, NamedKey};

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app
}

/// Pose ce nœud dans cette membrane, où qu'il soit : `add_annotation` la choisirait par la place.
fn poser(app: &mut GlucoseApp, mut noeud: Annotation, dans: Option<&str>) {
    noeud.set_membrane_id(dans.map(str::to_string));
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.push(noeud);
    }
}

fn membrane(app: &mut GlucoseApp, id: &str, titre: Option<&str>, dans: Option<&str>) {
    let mut m = Annotation::membrane(id, 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = titre.map(str::to_string);
    }
    poser(app, m, dans);
}

fn texte(app: &mut GlucoseApp, id: &str, dit: &str, dans: Option<&str>) {
    poser(app, Annotation::text(id, 0.0, 0.0, dit), dans);
}

/// Ouvre la recherche et y écrit, comme le clavier ; la palette la suit.
fn chercher(app: &mut GlucoseApp, mot: &str) {
    assert!(app.executer(Commande::Chercher));
    if let Some((q, _)) = &mut app.ui.question {
        q.champ.as_mut().expect("un champ").texte = mot.to_string();
    }
    app.suivre_la_palette();
}

fn question(app: &GlucoseApp) -> &Question {
    &app.ui.question.as_ref().expect("la recherche").0
}

/// Les résultats de la page : le rang, la phrase, les rails.
fn page(app: &GlucoseApp) -> Vec<(usize, String, Vec<Rail>)> {
    let q = question(app);
    let mut v = Vec::new();
    for (libelle, reponse) in &q.choix {
        if let Reponse::Choix(i) = reponse {
            let (_, p) = (q.precisions.iter())
                .find(|(r, _)| r == reponse)
                .expect("une précision");
            v.push((*i, libelle.clone(), p.rails.clone()));
        }
    }
    v
}

/// Les noms écrits au-dessus de chaque rangée.
fn noms(app: &GlucoseApp) -> Vec<Vec<String>> {
    (page(app).into_iter())
        .map(|(_, _, rails)| rails.into_iter().filter_map(|r| r.nom).collect())
        .collect()
}

fn placee(app: &GlucoseApp) -> Placee {
    placer(
        question(app),
        &app.renderer.typography,
        (1280.0, 1000.0),
        1.0,
    )
}

/// « Idées », qui contient « Plugins » ; « À faire », à côté ; un texte dehors.
fn trois_membranes() -> GlucoseApp {
    let mut app = app();
    membrane(&mut app, "idees", Some("**Idées**"), None);
    membrane(&mut app, "plugins", Some("Plugins"), Some("idees"));
    membrane(&mut app, "afaire", Some("À faire"), None);
    texte(&mut app, "t1", "L'eau claire", Some("idees"));
    texte(&mut app, "t2", "L'eau vive", Some("plugins"));
    texte(&mut app, "t3", "L'eau lourde", Some("afaire"));
    texte(&mut app, "t4", "L'eau de mer", None);
    app
}

/// **RAILS-2 — chaque membrane écrit son nom une fois**, là où elle commence ; les rangées seules se
/// comptent, et toutes réservent la même largeur, celle qui n'est dans aucune membrane comprise.
#[test]
fn rails_2_chaque_membrane_se_nomme_une_fois() {
    let mut app = trois_membranes();
    chercher(&mut app, "eau");
    let q = question(&app);
    assert!(q.texte.starts_with("4 résultats"), "{}", q.texte);
    assert_eq!(q.choix.len(), 4, "un nom n'est pas une réponse");
    assert_eq!(
        noms(&app),
        [vec!["Idées"], vec!["Plugins"], vec!["À faire"], vec![]]
    );
    let page = page(&app);
    assert!(
        page.iter().all(|(_, _, rails)| rails.len() == 2),
        "les phrases s'alignent : {page:?}"
    );
    let (idees, a_faire) = (&page[1].2[0], &page[2].2[0]);
    assert!(
        idees.finit && a_faire.commence,
        "deux membranes voisines ne partagent jamais un trait"
    );
}

/// **RAILS-3 — un nom ne se choisit pas** : la souris n'y trouve aucune réponse, les flèches passent
/// d'un résultat au suivant, Entrée va au résultat en évidence.
#[test]
fn rails_3_un_nom_ne_se_choisit_pas() {
    let mut app = trois_membranes();
    chercher(&mut app, "eau");
    let p = placee(&app);
    for n in 1..3 {
        let ((x, y, w, _), _, reponse) = p.boutons[n].clone();
        let (_, haut, _, h) = p.boutons[n - 1].0;
        assert!(y > haut + h + 10.0, "la place d'un nom au-dessus de {n}");
        assert_eq!(reponse_sous(&p, x + w / 2.0, y - 5.0), None, "sur le nom");
        assert_eq!(reponse_sous(&p, x + w / 2.0, y + 5.0), Some(reponse));
    }
    for attendue in ["L'eau vive", "L'eau lourde"] {
        app.touche_de_la_question(&Key::Named(NamedKey::ArrowDown), true, None);
        let q = question(&app);
        assert_eq!(q.choix[q.focus].0, attendue);
    }
    app.touche_de_la_question(&Key::Named(NamedKey::Enter), true, None);
    assert_eq!(app.store.selected_annotation_ids, ["t3"]);
}

/// **RAILS-4 — une page qui commence au milieu d'une membrane redit son nom**, une fois.
#[test]
fn rails_4_la_page_redit_le_nom() {
    let mut app = app();
    membrane(&mut app, "m", Some("Idées"), None);
    for k in 0..12 {
        texte(&mut app, &format!("t{k}"), "de l'eau", Some("m"));
    }
    chercher(&mut app, "eau");
    let montres = page(&app).len();
    assert_eq!(montres, MONTRES - 1, "le nom prend la place d'une rangée");
    for _ in 0..montres {
        app.touche_de_la_question(&Key::Named(NamedKey::ArrowDown), true, None);
    }
    assert_eq!(page(&app)[0].0, 1, "la fenêtre a suivi l'évidence");
    let noms = noms(&app);
    assert_eq!(noms[0], ["Idées"]);
    assert!(noms[1..].iter().all(Vec::is_empty), "une seule fois");
}

/// **RAILS-5 — la palette garde sa hauteur, et tout se voit** : vingt-cinq membranes d'un résultat, au
/// doigt, « ↓ » puis « ↑ » les montrent toutes ; aucune page n'est plus haute que sans membrane, et
/// la dernière est pleine.
#[test]
fn rails_5_la_page_tient_et_tout_se_voit() {
    let mut app = app();
    for k in 0..25 {
        membrane(&mut app, &format!("m{k}"), Some("Idées"), None);
        texte(
            &mut app,
            &format!("t{k}"),
            "de l'eau",
            Some(&format!("m{k}")),
        );
    }
    chercher(&mut app, "eau");
    let premiere = page(&app).len();
    let tous: BTreeSet<usize> = (0..25).collect();
    for fleche in ["↓", "↑"] {
        let mut vus = BTreeSet::new();
        for _ in 0..25 {
            vus.extend(page(&app).iter().map(|(i, _, _)| *i));
            let p = placee(&app);
            let ((_, bas, _, h), _, _) = p.boutons.last().expect("des rangées");
            let reste = p.carte.1 + p.carte.3 - (bas + h);
            assert!(reste >= 0.0, "la carte contient ses rangées");
            let rangees = p.boutons.len() - page(&app).len();
            let sans_nom = (MONTRES + rangees) as f32 * CIBLE_DU_DOIGT;
            let (_, champ, _, champ_h) = p.champ.as_ref().expect("un champ").0;
            assert!(
                bas + h - (champ + champ_h) <= sans_nom + CIBLE_DU_DOIGT / 2.0,
                "la page déborde : {:?}",
                p.boutons
            );
            let suite = (question(&app).choix.iter())
                .find(|(l, _)| l.starts_with(fleche))
                .map(|(_, r)| *r);
            let Some(suite) = suite else { break };
            app.repondre_a_la_question(Some(suite));
        }
        assert_eq!(vus, tous, "{fleche}");
        assert_eq!(page(&app).len(), premiere, "{fleche} : une page pleine");
    }
}

/// **RAILS-6 — une membrane sans titre le dit**, comme dans l'arbre des membranes ; une membrane
/// trouvée est sa propre rangée : son nom ne s'écrit pas une seconde fois au-dessus d'elle.
#[test]
fn rails_6_sans_titre_et_la_membrane_trouvee() {
    let mut app = app();
    membrane(&mut app, "muette", None, None);
    texte(&mut app, "t1", "de l'eau", Some("muette"));
    membrane(&mut app, "douce", Some("Eau douce"), None);
    texte(&mut app, "t2", "de l'eau aussi", Some("douce"));
    chercher(&mut app, "eau");
    let page = page(&app);
    let rail = |phrase: &str| {
        let (_, _, rails) = (page.iter())
            .find(|(_, l, _)| l == phrase)
            .expect("une rangée");
        rails[0].clone()
    };
    assert_eq!(rail("de l'eau").nom.as_deref(), Some("(sans titre)"));
    let douce = rail("Eau douce");
    assert!(douce.commence && douce.nom.is_none(), "{douce:?}");
    let dedans = rail("de l'eau aussi");
    assert!(!dedans.commence && dedans.nom.is_none(), "{dedans:?}");
}

/// **RAILS-10 — un nom se lit en entier** : un point au milieu ne le coupe pas, sinon deux membranes
/// différentes porteraient le même. Sa seconde ligne ne s'écrit pas.
#[test]
fn rails_10_un_nom_se_lit_en_entier() {
    let mut app = app();
    for (m, titre) in [("a", "M. Dupont\nParis"), ("b", "M. Durand")] {
        membrane(&mut app, m, Some(titre), None);
        texte(&mut app, &format!("t-{m}"), "de l'eau", Some(m));
    }
    chercher(&mut app, "eau");
    assert_eq!(noms(&app), [["M. Dupont"], ["M. Durand"]]);
}

/// **Au téléphone, les noms des membranes comptent dans la place** : ce qu'on voit et ce que la palette annonce font le total,
/// quand tout tiendrait sans eux, quand un résultat est à lui seul plus haut que l'écran, et entre les deux.
#[test]
fn palette_634_les_noms_des_membranes_comptent_dans_la_place() {
    let mut etroites = 0;
    for (membranes, profondes) in [(2, 1), (7, 1), (12, 2), (3, 9)] {
        let mut app = app();
        app.ui.documents_ranges = true;
        for m in 0..membranes {
            for p in 0..profondes {
                let (id, dans) = (format!("m{m}-{p}"), format!("m{m}-{}", p.max(1) - 1));
                let dans = (p > 0).then_some(dans.as_str());
                membrane(&mut app, &id, Some("Une bulle"), dans);
            }
            for n in 0..2 {
                let dans = format!("m{m}-{}", profondes - 1);
                texte(&mut app, &format!("t{m}-{n}"), "L'eau claire", Some(&dans));
            }
        }
        chercher(&mut app, "eau");
        assert_eq!(page(&app)[0].2.len(), profondes, "aveugle : sans rail");
        etroites += crate::commandes::palette::defiler::tests::a_toutes_les_tailles(&mut app);
    }
    assert!(etroites > 0, "aveugle : aucune n'était à l'étroit");
}
