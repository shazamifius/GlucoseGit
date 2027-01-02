//! **La palette défile** : l'évidence au clavier, la fenêtre à la molette et au doigt.
//!
//! Une seule loi place la fenêtre ([`suivre_l_evidence`]) : l'évidence y reste toujours, et la
//! fenêtre ne bouge que si l'évidence en sort. La molette et les rangées « ↑ / ↓ » déplacent la
//! fenêtre, et l'évidence les suit à son bord.

use super::{chercher, But, Etat};
use crate::app::GlucoseApp;
use crate::persist::documents::MONTRES;
use crate::ui::question::{tiennent, Suite};
use winit::keyboard::{Key, NamedKey};

/// **Combien de rangées montre la fenêtre qui commence ici** : ce qui tient au téléphone, [`MONTRES`] ailleurs ; dans une recherche, les
/// noms des membranes prennent leur place sur elles (fiche 270) — la palette garde sa hauteur.
pub(super) fn page(etat: &Etat, debut: usize) -> usize {
    let places = etat.tient.unwrap_or(MONTRES);
    match etat.but {
        But::Chercher if !etat.serree => chercher::rails::page(&etat.trouves, debut, places),
        _ => places,
    }
}

/// **Où commence la fenêtre qui finit juste avant `fin`** : le plus haut qu'elle peut.
pub(super) fn remonter(etat: &Etat, fin: usize) -> usize {
    let mut debut = fin.saturating_sub(1);
    while debut > 0 && debut - 1 + page(etat, debut - 1) >= fin {
        debut -= 1;
    }
    debut
}

/// **La fenêtre qui garde l'évidence** : elle ne bouge que si l'évidence en sort, juste assez.
fn suivre_l_evidence(etat: &mut Etat, total: usize) {
    etat.choisie = etat.choisie.min(total.saturating_sub(1));
    if etat.choisie < etat.debut {
        etat.debut = etat.choisie;
    } else if etat.choisie >= etat.debut + page(etat, etat.debut) {
        etat.debut = remonter(etat, etat.choisie + 1);
    }
}

impl GlucoseApp {
    /// L'état de la palette posée, s'il y en a une.
    fn etat_de_la_palette(&self) -> Option<Etat> {
        match &self.ui.question {
            Some((_, Suite::Palette(etat))) => Some(etat.clone()),
            _ => None,
        }
    }

    /// **Une touche pour la palette** : les flèches et Tab déplacent l'évidence d'une
    /// commande, Page haut et Page bas d'une fenêtre. Rend `false` si la touche n'est pas à elle
    /// — Entrée, Échap et l'écriture restent à la question.
    pub(crate) fn touche_de_la_palette(&mut self, touche: &Key, arriere: bool) -> bool {
        if self.epingler_au_clavier(touche) {
            return true;
        }
        let Some(mut etat) = self.etat_de_la_palette() else {
            return false;
        };
        if matches!(touche, Key::Named(NamedKey::Enter)) && arriere {
            let allume = chercher::a_allumer(&etat).is_some();
            if allume {
                self.repondre_a_la_question(Some(chercher::TOUS_LES_ALLUMER));
            }
            return allume;
        }
        let pas: isize = match touche {
            Key::Named(NamedKey::ArrowDown) => 1,
            Key::Named(NamedKey::ArrowUp) => -1,
            Key::Named(NamedKey::Tab) if arriere => -1,
            Key::Named(NamedKey::Tab) => 1,
            Key::Named(NamedKey::PageDown) => page(&etat, etat.debut) as isize,
            Key::Named(NamedKey::PageUp) => -(page(&etat, etat.debut) as isize),
            _ => return false,
        };
        let total = self.total_de_la_palette(&etat);
        // Elle part de ce qu'on voit encadré.
        let vue = self.a_conseiller(&etat).unwrap_or(etat.choisie);
        etat.choisie = vue.saturating_add_signed(pas);
        etat.a_la_main = true;
        suivre_l_evidence(&mut etat, total);
        self.poser_la_palette(etat);
        true
    }

    /// **Fait défiler la fenêtre de `rangees`** — la molette, le pavé, les rangées « ↑ / ↓ » :
    /// l'évidence reste dans la fenêtre, à son bord si elle en sortait.
    pub(crate) fn defiler_la_palette(&mut self, rangees: isize) {
        let Some(mut etat) = self.etat_de_la_palette() else {
            return;
        };
        let total = self.total_de_la_palette(&etat);
        let dernier_debut = remonter(&etat, total);
        etat.debut = etat.debut.saturating_add_signed(rangees).min(dernier_debut);
        let derniere = etat.debut + page(&etat, etat.debut) - 1;
        etat.choisie = etat.choisie.clamp(etat.debut, derniere);
        etat.a_la_main = false;
        suivre_l_evidence(&mut etat, total);
        self.poser_la_palette(etat);
    }

    /// **Au téléphone, la palette montre ce qui tient à l'écran**, au-dessus du clavier ; la rangée en évidence y reste quand il
    /// sort ou rentre. Dix, toujours : la moitié d'un écran haut restait vide, et le clavier sorti en cachait quatre, que
    /// « ↓ plus bas » ne comptait pas.
    pub(super) fn recadrer_la_palette(&mut self) {
        let (true, Some((q, Suite::Palette(avant)))) =
            (self.ui.documents_ranges, &self.ui.question)
        else {
            return;
        };
        let ecran = self.ui.ecran_de_la_question(self.taille_de_la_fenetre());
        let echelle = self.ui.scale_factor;
        let total = self.total_de_la_palette(avant);
        // Sous son titre entier, celui qu'elle porte ou non : la place ne dépend pas de ce qu'elle a déjà choisi, et rien ne tremble.
        let titre = avant.but.titre();
        let places = tiennent(q, titre, &self.renderer.typography, ecran, echelle);
        // La liste des documents finit par « Annuler », une recherche par « Allumer les 25 », puis par les fonctions qu'elle nomme
        // (fiche 666) ; « plus haut » et « plus bas » prennent chacune une place.
        let finit = match avant.but {
            But::Ouvrir => self.au_bas_de_la_liste().len(),
            _ => usize::from(chercher::a_allumer(avant).is_some()),
        };
        let libres = places.saturating_sub(finit + avant.fonctions.len());
        // Dans une recherche, les noms des membranes prennent aussi la leur.
        let (toutes, la_plus_haute) = match avant.but {
            But::Chercher => (
                (libres > 0 || total == 0)
                    && chercher::rails::page(&avant.trouves, 0, libres) >= total,
                chercher::rails::la_plus_haute(&avant.trouves),
            ),
            _ => (total <= libres, 1),
        };
        let (tient, serree) = if toutes {
            (libres, false)
        } else if libres >= la_plus_haute + 2 {
            (libres - 2, false)
        } else {
            (places, true)
        };
        let tient = Some(tient);
        if (avant.tient, avant.serree) == (tient, serree) {
            return;
        }
        let mut etat = Etat {
            tient,
            serree,
            ..avant.clone()
        };
        suivre_l_evidence(&mut etat, total);
        etat.debut = etat.debut.min(remonter(&etat, total));
        self.poser_la_palette(etat);
    }

    /// **Son titre** ; ou, quand « plus haut » et « plus bas » n'ont pas leur place, les rangées qu'on voit : « 3 à 4 sur 72 ».
    pub(super) fn titre_de_la_palette(&self, etat: &Etat) -> String {
        if !etat.serree {
            return etat.but.titre().into();
        }
        let total = self.total_de_la_palette(etat);
        let fin = (etat.debut + page(etat, etat.debut)).min(total);
        match etat.debut + 1 {
            seule if seule == fin => format!("{fin} sur {total}"),
            premiere => format!("{premiere} à {fin} sur {total}"),
        }
    }

    /// La palette posée a des rangées que sa fenêtre ne montre pas.
    pub(crate) fn la_palette_cache_des_rangees(&self) -> bool {
        self.etat_de_la_palette()
            .is_some_and(|e| e.debut > 0 || self.total_de_la_palette(&e) > page(&e, e.debut))
    }

    /// **La molette sur la palette**, par la loi des listes (🐞 111) : une rangée par cran ; le
    /// pavé, une rangée par hauteur de rangée parcourue — le reste attend le geste suivant. Rend
    /// `false` sans palette.
    pub(crate) fn molette_sur_la_palette(&mut self, delta: winit::event::MouseScrollDelta) -> bool {
        if self.etat_de_la_palette().is_none() {
            return false;
        }
        let pas = crate::theme::CIBLE_DU_DOIGT * self.densite() as f32;
        let rangees = self.ui.molette_de_la_palette.rangees(delta, pas);
        if rangees != 0 {
            self.defiler_la_palette(rangees);
        }
        true
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// **La fenêtre garde l'évidence**, et ne bouge que juste assez.
    #[test]
    fn test_p4_la_fenetre_suit_l_evidence_juste_assez() {
        let mut etat = Etat {
            filtre: String::new(),
            debut: 0,
            choisie: MONTRES,
            ..Etat::default()
        };
        suivre_l_evidence(&mut etat, 50);
        assert_eq!(
            etat.debut, 1,
            "une rangée sous la fenêtre : elle descend d'une"
        );
        etat.choisie = 0;
        suivre_l_evidence(&mut etat, 50);
        assert_eq!(etat.debut, 0);
        etat.choisie = 99;
        suivre_l_evidence(&mut etat, 50);
        assert_eq!(
            (etat.choisie, etat.debut),
            (49, 50 - MONTRES),
            "bornée à la dernière"
        );
    }

    /// **Au téléphone, la palette montre ce qui tient, et rien de plus** : aucune réponse cachée, aucune place perdue ; la rangée en
    /// évidence se voit encore quand le clavier sort, et la fin de la liste se remplit quand il rentre. Sur un ordinateur, dix.
    #[test]
    fn palette_634_au_telephone_elle_montre_ce_qui_tient() {
        let mut app = GlucoseApp::new();
        app.ouvrir_la_palette(But::ChangerLeRaccourci);
        app.suivre_la_palette();
        let montrees = |app: &GlucoseApp| {
            let etat = app.etat_de_la_palette().expect("la palette");
            (etat.debut, page(&etat, etat.debut), etat.choisie)
        };
        assert_eq!(montrees(&app).1, MONTRES, "sur un ordinateur");

        app.ui.documents_ranges = true;
        let total = app.total_de_la_palette(&app.etat_de_la_palette().unwrap());
        let juste = |app: &mut GlucoseApp, clavier: f32| {
            app.ui.marges.clavier = clavier;
            app.suivre_la_palette();
            let (q, _) = app.ui.question.as_ref().unwrap();
            let ecran = app.ui.ecran_de_la_question(app.taille_de_la_fenetre());
            let typo = &app.renderer.typography;
            let p = crate::ui::question::placer(q, typo, ecran, app.ui.scale_factor);
            assert_eq!(p.boutons.len(), q.choix.len(), "aucune cachée");
            let (debut, page, choisie) = montrees(app);
            assert!(
                (debut..debut + page).contains(&choisie),
                "l'évidence se voit"
            );
            let fleches = usize::from(debut > 0) + usize::from(debut + page < total);
            let vides = tiennent(q, &q.titre, typo, ecran, app.ui.scale_factor) - page - fleches;
            assert!(vides < 2, "{vides} places perdues");
            page
        };
        let rentre = juste(&mut app, 0.0);
        app.touche_de_la_palette(&Key::Named(NamedKey::PageDown), false);
        app.defiler_la_palette(0);
        let sorti = juste(&mut app, 330.0);
        assert!(sorti < MONTRES && MONTRES < rentre, "{sorti} et {rentre}");
        app.defiler_la_palette(total as isize);
        juste(&mut app, 330.0);
        assert_eq!(juste(&mut app, 0.0), rentre);
        let (debut, page, _) = montrees(&app);
        assert_eq!(debut + page, total, "la fin remplit l'écran");
    }

    /// Ce que la palette montre, et ce qu'elle dit cacher au-dessus et au-dessous.
    fn comptes(app: &GlucoseApp) -> (usize, usize, usize) {
        let (q, _) = app.ui.question.as_ref().unwrap();
        let apres = |signe: char| {
            let dite = q.choix.iter().find_map(|(l, _)| l.strip_prefix(signe));
            dite.map_or(0, |l| l.split_whitespace().next().unwrap().parse().unwrap())
        };
        let montrees = (q.choix.iter())
            .filter(|(_, r)| matches!(r, crate::ui::question::Reponse::Choix(_)))
            .count();
        let ou = &q.titre;
        if app.etat_de_la_palette().unwrap().serree {
            let nombres: Vec<usize> = ou
                .split_whitespace()
                .filter_map(|m| m.parse().ok())
                .collect();
            let (premiere, total) = (nombres[0], nombres[nombres.len() - 1]);
            let fin = nombres[nombres.len() - 2];
            assert_eq!((apres('↑'), apres('↓')), (0, 0), "dit deux fois");
            assert_eq!(montrees, fin + 1 - premiere, "le titre ment : {ou}");
            return (premiere - 1, montrees, total - fin);
        }
        (apres('↑'), montrees, apres('↓'))
    }

    /// Vérifie cette palette à chaque taille ; rend combien de fois elle était à l'étroit.
    pub(in crate::commandes::palette) fn a_toutes_les_tailles(app: &mut GlucoseApp) -> usize {
        let mut serrees = 0;
        let (w, h) = app.taille_de_la_fenetre();
        let total = app.total_de_la_palette(&app.etat_de_la_palette().unwrap());
        // 220 : la moitié d'un écran partagé, où un titre prend deux lignes.
        for (l, sous_la_main) in [
            (220.0, 500),
            (360.0, 900),
            (411.0, 900),
            (640.0, 360),
            (914.0, 411),
        ] {
            for reste in (60..=sous_la_main).step_by(7) {
                app.ui.marges.droite = w - l;
                app.ui.marges.clavier = h - reste as f32;
                for vers in [-(total as isize), total as isize / 2, total as isize] {
                    app.suivre_la_palette();
                    app.defiler_la_palette(vers);
                    let avant = app.ui.question.clone();
                    app.suivre_la_palette();
                    assert_eq!(app.ui.question, avant, "{l}x{reste} : elle tremble");
                    let (haut, vues, bas) = comptes(app);
                    assert_eq!(haut + vues + bas, total, "{l}x{reste}");
                    assert!(vues > 0);
                    serrees += usize::from(app.etat_de_la_palette().unwrap().serree);
                    let (q, _) = app.ui.question.as_ref().unwrap();
                    let ecran = app.ui.ecran_de_la_question((w, h));
                    let typo = &app.renderer.typography;
                    let p = crate::ui::question::placer(q, typo, ecran, app.ui.scale_factor);
                    use crate::ui::question::Reponse;
                    let posees: Vec<Reponse> = p.boutons.iter().map(|b| b.2).collect();
                    let voulues: Vec<Reponse> = q.choix.iter().map(|c| c.1).collect();
                    assert_eq!(posees, voulues, "{l}x{reste} : cachée");
                    let (_, haut, _, h) = p.boutons.last().unwrap().0;
                    let bas = haut + h;
                    assert!(bas <= ecran.1 + 0.5, "{l}x{reste} : sous le clavier, {bas}");
                    let choisie = Reponse::Choix(app.etat_de_la_palette().unwrap().choisie);
                    assert!(posees.contains(&choisie), "{l}x{reste} : l'évidence");
                }
            }
        }
        serrees
    }

    /// **Ce qu'on voit, et ce que la palette annonce, font le total** : à toutes les tailles d'écran, clavier rentré, sorti, ou
    /// plus haut que prévu, le téléphone debout ou couché, au début, au milieu et à la fin. Et rien ne se cache sous le clavier.
    #[test]
    fn palette_634_ce_qu_on_voit_et_ce_qu_elle_annonce_font_le_total() {
        let mut serrees = 0;
        for but in [But::Lancer, But::ChangerLeRaccourci, But::Interface] {
            let mut app = GlucoseApp::new();
            app.ui.documents_ranges = true;
            app.ouvrir_la_palette(but);
            serrees += a_toutes_les_tailles(&mut app);
        }
        assert!(serrees > 0, "aveugle : aucune n'était à l'étroit");
    }
}
