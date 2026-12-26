//! **Un autre supprime la membrane où je suis entré** (🐞 378), par de vraies lettres : il en laisse les nœuds là où lui les
//! voyait, et ma caméra fait ce pas-là, et aucun autre.

use super::*;
use crate::interactions::text_edit::keys::Command;
use glucose_core::store::journal::Main;
use glucose_core::store::participation::{Arrivee, Envoi};
use glucose_core::store::Store;

/// Moi, entré dans la minimisée, et un autre appareil du même canevas partagé, entré nulle part.
struct ADeux {
    moi: GlucoseApp,
    autre: Store,
    b: String,
    n: u64,
}

fn a_deux(portee: bool) -> ADeux {
    let mut moi = entre_dans_une_minimisee(portee);
    let b = moi.store.project.active_board_id.clone();
    // Un texte à écrire, dans la membrane, à côté des deux notes.
    let mut t = Annotation::text("t", 2_000.0, 2_200.0, "Un");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(240.0), Some(60.0));
    }
    t.set_membrane_id(Some("m".into()));
    if let Some(tableau) = moi.store.active_board_mut() {
        tableau.annotations.push(t);
    }
    assert!(moi.store.partager_ce_canevas("a7"));
    moi.store.relier_a_la_salle(true);
    moi.store.prendre_les_sortants();
    let mut autre = Store::new("ailleurs");
    autre.appareil = "appareilk3".into();
    autre.load_project(moi.store.project.clone());
    assert!(autre.rejoindre("k3", true, 1));
    autre.relier_a_la_salle(true);
    moi.suivre_le_focus(ECRAN);
    ADeux {
        moi,
        autre,
        b,
        n: 1,
    }
}

impl ADeux {
    /// Ce que l'autre vient de faire attend à ma porte, sans être appliqué.
    fn poster(&mut self) {
        self.autre.partager_les_gestes();
        for s in self.autre.prendre_les_sortants() {
            self.n += 1;
            let Envoi::Geste(geste) = s.envoi else {
                panic!("un geste");
            };
            let main = Main::Participant {
                nom: "K3".into(),
                marque: "k3".into(),
            };
            let (n, id) = (self.n, s.id);
            self.moi.store.recevoir(Arrivee { n, id, main, geste });
        }
    }

    /// Mon image suivante : tout ce qui attendait s'applique d'un coup.
    fn mon_image(&mut self) {
        self.moi.store.appliquer_les_arrivees();
        self.moi.suivre_la_saisie_delogee();
        self.moi.suivre_le_focus(ECRAN);
    }

    fn supprimer(&mut self, qui: &[&str]) {
        self.autre.remove_annotations(&self.b, qui);
    }

    fn glisser(&mut self, qui: &str, (x, y): (f64, f64)) {
        self.autre
            .update_annotation(&self.b, qui, |a| a.translate(x, y));
    }

    fn focus(&self) -> Option<&str> {
        self.moi.store.focus.as_deref()
    }

    fn vue(&self) -> Viewport {
        self.moi.store.viewport()
    }

    fn vraie(&self, id: &str) -> f64 {
        let a = self.moi.store.project.annotation(&self.b, id);
        a.expect(id).bounds().left
    }
}

/// Il la supprime : à mon écran, personne ne saute ; quand il la rend, non plus. Un nœud qu'il glisse n'emmène pas ma vue.
#[test]
fn bug_378_un_autre_supprime_la_minimisee_ou_je_suis() {
    for (portee, passe_par_une_autre) in [(false, false), (true, false), (true, true)] {
        let mut d = a_deux(portee);
        if passe_par_une_autre {
            let vue = d.vue();
            for m in ["dehors", "m"] {
                d.moi.entrer_dans(m);
                d.moi.vol = Default::default();
                d.moi.focus.etat.t -= 10_000;
                d.moi.store.set_viewport(&d.b, vue);
                d.moi.suivre_le_focus(ECRAN);
            }
            assert_eq!(d.focus(), Some("m"));
        }
        let (la, vraie) = (a_l_ecran(&d.moi), d.vraie("a"));
        d.supprimer(&["m"]);
        d.poster();
        d.mon_image();
        assert_ne!(d.vraie("a"), vraie, "chez lui, elle se voyait ailleurs");
        assert_eq!(d.focus(), portee.then_some("dehors"));
        assert_eq!(a_l_ecran(&d.moi), la, "partie, portée {portee}");
        assert!(d.autre.undo());
        d.poster();
        d.mon_image();
        assert_eq!(d.focus(), Some("m"), "on y est de nouveau");
        assert_eq!(a_l_ecran(&d.moi), la, "rendue, portée {portee}");

        let vue = d.vue();
        d.glisser("a", (300.0, 0.0));
        d.poster();
        d.mon_image();
        assert_eq!(d.vue(), vue, "glissé");
    }
}

/// **Tout arrive d'un coup, au retour d'une coupure** : il l'a supprimée, et a glissé des nœuds avant et après. Pendant ce temps
/// j'en ai glissé un aussi. Ma vue ne fait que le pas de la suppression : ce qui n'a pas été glissé reste au même point.
#[test]
fn bug_378_au_retour_d_une_coupure_la_vue_ne_fait_que_ce_pas() {
    for portee in [false, true] {
        let mut d = a_deux(portee);
        let la = a_l_ecran(&d.moi);
        d.moi
            .store
            .update_annotation(&d.b, "t", |a| a.translate(0.0, 90.0));
        d.moi.suivre_le_focus(ECRAN);
        d.glisser("voisine", (40.0, 700.0));
        d.supprimer(&["m"]);
        // Le premier nœud de la membrane : celui que ma vue aurait suivi.
        d.glisser("a", (300.0, -200.0));
        d.glisser("voisine", (-900.0, 0.0));
        d.poster();
        d.mon_image();
        let ici = a_l_ecran(&d.moi);
        assert_eq!(ici[1], la[1], "« b » n'a pas été glissé, portée {portee}");
        let echelle = d.vue().scale;
        let pas = [0, 1].map(|i| ((ici[0].1[i] - la[0].1[i]) / echelle).round());
        assert_eq!(pas, [300.0, -200.0], "« a » va où il l'a glissé");
    }
}

/// **Deux suppressions d'un coup, l'une dans l'autre** : les deux pas s'ajoutent, dans les deux ordres, et d'un seul geste.
#[test]
fn bug_378_deux_suppressions_l_une_dans_l_autre() {
    let ordres: [&[&[&str]]; 3] = [
        &[&["m"], &["dehors"]],
        &[&["dehors"], &["m"]],
        &[&["dehors", "m"]],
    ];
    for ordre in ordres {
        let mut d = a_deux(true);
        let la = a_l_ecran(&d.moi);
        for qui in ordre {
            d.supprimer(qui);
        }
        d.poster();
        d.mon_image();
        assert_eq!(d.focus(), None, "{ordre:?}");
        assert_eq!(a_l_ecran(&d.moi), la, "parties, {ordre:?}");
        for _ in ordre {
            assert!(d.autre.undo());
        }
        d.poster();
        d.mon_image();
        assert_eq!(d.focus(), Some("m"), "{ordre:?}");
        assert_eq!(a_l_ecran(&d.moi), la, "rendues, {ordre:?}");
    }
}

/// **J'écris dans un de ses textes** : mes lettres, mon curseur et ma vue restent, et la suite s'écrit là où le texte est allé.
#[test]
fn bug_378_j_ecris_dans_un_texte_de_la_membrane() {
    let mut d = a_deux(true);
    d.moi.start_text_edit("t".into(), "Un".into());
    let taper = |app: &mut GlucoseApp, mots: &str| {
        for c in mots.chars() {
            app.apply_text_command(Command::Insert(c.to_string()), false);
        }
    };
    taper(&mut d.moi, " mot de plus");
    d.moi.vol = Default::default();
    let session = d.moi.editing_session.as_mut().expect("en saisie");
    session.selection = glucose_core::text::Selection::at(5);
    let au_milieu = d.moi.editing_session.clone().expect("en saisie");
    let (la, vraie) = (a_l_ecran(&d.moi), d.vraie("t"));
    d.supprimer(&["m"]);
    d.poster();
    d.mon_image();
    let session = d.moi.editing_session.as_ref().expect("la saisie reste");
    assert_eq!(session.buffer, au_milieu.buffer);
    assert_eq!(session.selection, au_milieu.selection);
    assert_eq!(a_l_ecran(&d.moi), la);
    let allee = d.vraie("t");
    assert_ne!(allee, vraie, "le texte a changé de place dans le document");

    taper(&mut d.moi, "-");
    d.moi.commit_editing();
    let a = d.moi.store.project.annotation(&d.b, "t").expect("le texte");
    assert_eq!(a.own_text().as_deref(), Some("Un mo-t de plus"));
    assert_eq!(d.vraie("t"), allee, "la frappe ne le ramène pas");
    assert_eq!(a_l_ecran(&d.moi), la);
}

/// Supprimée par moi, du dehors, puis rendue ; j'y entre, et `Ctrl+Y` la supprime encore : ma vue suit son pas de même.
#[test]
fn bug_378_refaire_du_dedans_une_suppression_du_dehors() {
    let mut app = entre_dans_une_minimisee(false);
    let b = app.store.project.active_board_id.clone();
    let vue = app.store.viewport();
    assert!(app.sortir_de_la_membrane());
    app.vol = Default::default();
    app.suivre_le_focus(ECRAN);
    app.store.remove_annotations(&b, &["m"]);
    app.suivre_le_focus(ECRAN);
    assert!(app.store.undo());
    app.store.set_viewport(&b, vue);
    app.entrer_dans("m");
    app.vol = Default::default();
    app.focus.etat.t -= 10_000;
    app.store.set_viewport(&b, vue);
    app.suivre_le_focus(ECRAN);
    let la = a_l_ecran(&app);
    assert!(app.store.redo());
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.store.focus, None);
    assert_eq!(a_l_ecran(&app), la);
}
