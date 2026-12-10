//! **Étirer, c'est pousser** (fiche 278, Mary ; tranché le 08/12) : une membrane étirée grandit pour
//! contenir son contenu — le bas et la droite de ce qu'elle porte, plus `STRETCH_PADDING` — et
//! **pousse ce qu'elle rencontre** par la loi de la fiche 145 ([`Store::pousser_en_ecrivant`]) :
//! ses voisins s'écartent, la membrane qui la contient grandit à son tour. Rien n'est avalé,
//! rien ne se chevauche, et défaire (un seul `Ctrl+Z`, dans le geste ouvert de l'appelant) rend
//! tout. Elle ne rétrécit jamais d'elle-même, et **bute sur une photo verrouillée** (le mur du
//! 🐞 78) : arrêtée, elle le dit ([`Store::etirees_arretees`]) et reprend quand le mur la laisse
//! passer, dans un geste à part (`store/arret.rs`).
//!
//! Une fonction, appelée à chaque changement d'étendue : le passage au mode étiré, le dépôt d'un
//! nœud dedans, la boîte tirée à la poignée.

use super::Store;
use crate::geometry::Rect;
use crate::types::{Annotation, MembraneMode};

impl Store {
    /// **La boîte qu'une étirée doit avoir** pour contenir son contenu : la sienne, ou plus grande.
    /// `None` si ce n'est pas une membrane étirée, ou si elle contient déjà tout.
    pub fn boite_d_une_etiree(&self, board_id: &str, membrane: &str) -> Option<Rect> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        let Some(Annotation::Membrane {
            mode: MembraneMode::Stretched,
            ..
        }) = b.annotation(membrane)
        else {
            return None;
        };
        self.boite_qui_contient(board_id, membrane)
    }

    /// **La boîte qu'une membrane doit avoir pour contenir son contenu**, avec la marge de son mode
    /// à droite et en bas (la loi du cadre, `store/cadre.rs`) : la sienne, ou plus grande. `None`
    /// pour une minimisée, ou si elle contient déjà tout.
    pub(super) fn boite_qui_contient(&self, board_id: &str, membrane: &str) -> Option<Rect> {
        let (rect, (_, _, marge_droite, marge_bas)) = self.cadre_et_marge(board_id, membrane)?;
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        // Un seul passage, sans copie : ce que la membrane porte, directement (pas de `SpaceItem`
        // par nœud — sur un grand tableau, ces copies coûtaient plus que la poussée).
        let (mut droite, mut bas, mut porte) = (0.0_f64, 0.0_f64, false);
        let mut compter = |r: Rect| {
            droite = droite.max(r.right() - rect.left);
            bas = bas.max(r.bottom() - rect.top);
            porte = true;
        };
        for a in b
            .annotations
            .iter()
            .filter(|a| a.membrane_id() == Some(membrane))
        {
            if let Some(r) = a.rect() {
                compter(r);
            }
        }
        for i in b
            .images
            .iter()
            .filter(|i| i.membrane_id.as_deref() == Some(membrane))
        {
            compter(i.rect());
        }
        let voulue = Rect {
            width: rect.width.max(droite + marge_droite),
            height: rect.height.max(bas + marge_bas),
            ..rect
        };
        (porte && voulue != rect).then_some(voulue)
    }

    /// **Une étirée grandit pour contenir son contenu et pousse ce qu'elle rencontre.** À appeler
    /// dans le geste ouvert ; `origines` est celui de la poussée (la boîte d'origine de ce qu'elle a
    /// touché : effacer fait revenir). Rend vrai si la boîte a changé.
    pub fn etirer_pour_contenir(
        &mut self,
        board_id: &str,
        membrane: &str,
        origines: &mut Vec<(String, Rect)>,
    ) -> bool {
        let Some(voulue) = self.boite_d_une_etiree(board_id, membrane) else {
            return false;
        };
        self.grandir_jusqu_a(board_id, membrane, voulue, origines)
    }

    /// **Une membrane qui reçoit grandit pour contenir son contenu et pousse** (🐞 92) : l'étirée par
    /// sa loi, la classique jusqu'à la marge du cadre, à droite et en bas. Rend vrai si la boîte a
    /// changé.
    pub fn contenir(
        &mut self,
        board_id: &str,
        membrane: &str,
        origines: &mut Vec<(String, Rect)>,
    ) -> bool {
        let Some(voulue) = self.boite_qui_contient(board_id, membrane) else {
            return false;
        };
        self.grandir_jusqu_a(board_id, membrane, voulue, origines)
    }

    /// La membrane prend la boîte `voulue`, bornée au mur, et pousse ce qu'elle rencontre.
    fn grandir_jusqu_a(
        &mut self,
        board_id: &str,
        membrane: &str,
        voulue: Rect,
        origines: &mut Vec<(String, Rect)>,
    ) -> bool {
        let Some(avant) = (self.project.boards.iter().find(|b| b.id == board_id))
            .and_then(|b| b.annotation(membrane))
            .and_then(Annotation::rect)
        else {
            return false;
        };
        // **Elle bute au mur** (l'avertissement de Mary, le chef, 10/12) : par la loi de la poignée
        // (🐞 78), jamais par-dessus une photo verrouillée — `murs_d_une_etiree` dit laquelle.
        let voulue = self.borner_au_mur(board_id, origines, membrane, voulue);
        if voulue == avant {
            return false;
        }
        if !origines.iter().any(|o| o.0 == membrane) {
            origines.push((membrane.to_string(), avant));
        }
        self.set_annotation_rect(board_id, membrane, voulue);
        self.pousser_en_ecrivant(board_id, origines, membrane);
        true
    }

    /// **Les membranes où ces boites viennent d'arriver ou de grandir** : chacune se met à la taille de
    /// son contenu — l'étirée par sa loi, la classique jusqu'à la marge du cadre (🐞 92) —, en commençant par la plus profonde (ses parents suivent par la loi, puis sont
    /// revus). Rend vrai si une boîte a changé.
    pub fn etirer_autour(
        &mut self,
        board_id: &str,
        ids: &[String],
        origines: &mut Vec<(String, Rect)>,
    ) -> bool {
        let mut fait = false;
        let mut a_voir: Vec<String> = Vec::new();
        for id in ids {
            let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
                return false;
            };
            let mere = b.annotation(id).and_then(|a| a.membrane_id()).or_else(|| {
                (b.images.iter().find(|i| &i.id == id)).and_then(|i| i.membrane_id.as_deref())
            });
            if let Some(m) = mere.map(str::to_string).filter(|m| !a_voir.contains(m)) {
                a_voir.push(m);
            }
        }
        // Chaque étage revoit le suivant : une étirée qui grandit étire sa mère par la loi, mais
        // une mère étirée dont le contenu a grandi sans l'avoir poussée doit aussi se compter.
        let mut i = 0;
        while i < a_voir.len() {
            let m = a_voir[i].clone();
            fait |= self.contenir(board_id, &m, origines);
            let mere = (self.project.boards.iter().find(|b| b.id == board_id))
                .and_then(|b| b.annotation(&m))
                .and_then(|a| a.membrane_id())
                .map(str::to_string);
            if let Some(p) = mere.filter(|p| !a_voir.contains(p)) {
                a_voir.push(p);
            }
            i += 1;
        }
        fait
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::membrane_space::STRETCH_PADDING;
    use crate::types::Annotation;

    fn carte(id: &str, x: f64, y: f64, w: f64, h: f64) -> Annotation {
        let mut t = Annotation::text(id, x, y, "t");
        if let Annotation::Text { width, height, .. } = &mut t {
            (*width, *height) = (Some(w), Some(h));
        }
        t
    }

    fn tableau(voisins: i32, loin: i32) -> (Store, String) {
        let mut store = Store::new("Serre");
        let b = store.project.active_board_id.clone();
        let mut e = Annotation::membrane("E", 0.0, 0.0, 200.0, 200.0);
        if let Annotation::Membrane { mode, .. } = &mut e {
            *mode = MembraneMode::Stretched;
        }
        let mut dedans = carte("dedans", 20.0, 20.0, 700.0, 40.0);
        dedans.set_membrane_id(Some("E".into()));
        let mut boites = vec![e, dedans];
        for i in 0..voisins {
            let x = 230.0 + f64::from(i) * 60.0;
            boites.push(carte(&format!("v{i}"), x, 50.0, 60.0, 40.0));
        }
        for i in 0..loin {
            let (x, y) = (
                f64::from(i % 200) * 80.0,
                5000.0 + f64::from(i / 200) * 60.0,
            );
            boites.push(carte(&format!("loin{i}"), x, y, 60.0, 40.0));
        }
        // Directement dans le tableau : `add_annotation` est quadratique, ce n'est pas l'objet.
        if let Some(board) = store.active_board_mut() {
            board.annotations = boites;
        }
        (store, b)
    }

    fn boite(store: &Store, b: &str, id: &str) -> Rect {
        store
            .project
            .annotation(b, id)
            .and_then(Annotation::rect)
            .expect("une boîte")
    }

    /// **Une chaîne de poussées se termine, sur un tableau serré** (fiche 278) : une étirée, 300
    /// voisins collés en rangée à sa droite ; elle grandit de 500 : chaque voisin est poussé de
    /// proche en proche et aucun ne chevauche son suivant.
    #[test]
    fn etirer_4_une_chaine_de_poussees_se_termine_sur_un_tableau_serre() {
        let (mut store, b) = tableau(300, 0);
        assert!(store.etirer_pour_contenir(&b, "E", &mut Vec::new()));
        let mut gauche = boite(&store, &b, "E");
        assert!(gauche.right() >= 720.0 + STRETCH_PADDING, "{gauche:?}");
        for i in 0..300 {
            let v = boite(&store, &b, &format!("v{i}"));
            assert!(
                v.left >= gauche.right(),
                "v{i} chevauche : {gauche:?} {v:?}"
            );
            gauche = v;
        }
    }

    /// **La poussée d'un dépôt reste sous le budget d'une image** (100 par seconde : 10 ms) : une
    /// étirée qui pousse cinq voisins, dans un tableau de 20 000 nœuds.
    #[test]
    #[ignore = "banc de durée : se lance ici avant une publication (`-- --ignored`), jamais dans la suite"]
    fn etirer_5_la_poussee_tient_dans_une_image_sur_un_grand_tableau() {
        // La meilleure de cinq : sur une machine chargée (les épreuves tournent ensemble), une
        // mesure seule dit surtout qui d'autre calcule.
        let meilleure = (0..5)
            .map(|_| {
                let (mut store, b) = tableau(5, 20_000);
                let depart = std::time::Instant::now();
                assert!(store.etirer_pour_contenir(&b, "E", &mut Vec::new()));
                let duree = depart.elapsed();
                assert!(boite(&store, &b, "v0").left >= boite(&store, &b, "E").right());
                duree
            })
            .min()
            .expect("cinq mesures");
        assert!(
            meilleure.as_millis() < 10,
            "plus qu'une image : {meilleure:?}"
        );
    }

    /// **La poignée d'une étirée tient dans une image même quand elle pousse six mille voisins**
    /// (🐞 69, fiche 299) : au pilote, chaque mouvement de souris coûtait ~157 ms (la poussée
    /// relisait `origines` pour chaque nœud du tableau : quadratique). Une étirée, un mur de 6 000
    /// cartes contre son bord, 20 000 au loin ; la poignée avance de 6 par pas, 20 pas ; la médiane tient dans une image.
    #[test]
    #[ignore = "banc de durée : se lance ici avant une publication (`-- --ignored`), jamais dans la suite"]
    fn etirer_7_la_poignee_pousse_six_mille_voisins_dans_une_image() {
        let (mut store, b) = tableau(0, 20_000);
        let mut murs = Vec::new();
        for i in 0..6000 {
            let (x, y) = (210.0 + f64::from(i % 100) * 70.0, f64::from(i / 100) * 50.0);
            murs.push(carte(&format!("m{i}"), x, y, 60.0, 40.0));
        }
        store
            .active_board_mut()
            .expect("tableau")
            .annotations
            .extend(murs);
        let mut origines: Vec<(String, Rect)> = vec![("E".to_string(), boite(&store, &b, "E"))];
        let mut durees = Vec::new();
        for pas in 1..=20 {
            let e = boite(&store, &b, "E");
            store.set_annotation_rect(
                &b,
                "E",
                Rect::new(e.left, e.top, 200.0 + 6.0 * f64::from(pas), e.height),
            );
            let depart = std::time::Instant::now();
            store.pousser_en_ecrivant(&b, &mut origines, "E");
            durees.push(depart.elapsed());
        }
        assert!(boite(&store, &b, "m0").left >= boite(&store, &b, "E").right());
        // La médiane des vingt pas : sur une machine chargée (les épreuves tournent ensemble), un pas
        // seul dit surtout qui d'autre calcule.
        durees.sort();
        let mediane = durees[durees.len() / 2];
        assert!(
            mediane.as_millis() < 10,
            "un pas de poignée a pris {mediane:?} (médiane)"
        );
    }

    /// **Le travail de la poignée, compté, pas chronométré** (🐞 69, fiche 299) : un mur de 6 000
    /// cartes poussé par une étirée s'écrit **un groupe à la fois**, pas un nœud à la fois — le geste
    /// ouvert ne porte que quelques éditions, quelle que soit la machine qui lit l'épreuve. Un
    /// sabotage qui écrit chaque nœud seul fait monter ce nombre à 6 000.
    #[test]
    fn etirer_8_la_poussee_de_six_mille_voisins_s_ecrit_en_quelques_editions() {
        let (mut store, b) = tableau(0, 20_000);
        let murs: Vec<_> = (0..6000)
            .map(|i| {
                let (x, y) = (210.0 + f64::from(i % 100) * 70.0, f64::from(i / 100) * 50.0);
                carte(&format!("m{i}"), x, y, 60.0, 40.0)
            })
            .collect();
        store
            .active_board_mut()
            .expect("tableau")
            .annotations
            .extend(murs);
        let mut origines: Vec<(String, Rect)> = vec![("E".to_string(), boite(&store, &b, "E"))];
        store.journal.begin();
        let e = boite(&store, &b, "E");
        store.set_annotation_rect(&b, "E", Rect::new(e.left, e.top, 206.0, e.height));
        store.pousser_en_ecrivant(&b, &mut origines, "E");
        let (_, editions) = store.journal.en_cours().expect("geste ouvert");
        assert!(boite(&store, &b, "m0").left >= boite(&store, &b, "E").right());
        assert!(
            editions.len() <= 4,
            "{} éditions pour un pas de poignée",
            editions.len()
        );
    }
}
