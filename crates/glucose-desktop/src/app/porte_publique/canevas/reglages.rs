//! **Changer l'accès d'une IA du canevas** (fiches 637 § 5 et 648) : ouvrir une membrane de plus, en refermer une, reprendre tout,
//! choisir entre deux réglages qui se sont croisés.
//!
//! # REGLAGES-1 — ce qui se change est ce que l'écran montrait
//!
//! Une page garde l'IA telle qu'elle l'a montrée. Un autre administrateur l'a changée entre-temps : rien ne se fait, et on le dit.
//! L'évidence d'Entrée n'est jamais sur une réponse qui ouvre.

use super::ias::Ia;
use super::mots::Mode;
use crate::agents::publique::accords::le_jour;
use crate::app::agents::a_present;
use crate::app::GlucoseApp;
use crate::ui::question::{Champ, Famille, Precision, Question, Reponse, Suite};
use glucose_core::salle::registre::{Empreinte, Permis, Reglage};
use glucose_core::text::Selection;
use glucose_core::types::Id;

const UNE_AUTRE: Reponse = Reponse::Choix(3);
const MONTRER: Reponse = Reponse::Choix(4);
const REPRENDRE: Reponse = Reponse::Choix(5);
const LIRE: Reponse = Reponse::Choix(6);
const FERMER: Reponse = Reponse::Choix(7);

const CHANGE_AILLEURS: &str =
    "Cet accès vient de changer sur un autre appareil : rien n'est fait. Regarde où il en est.";

/// **Où l'on en est.** Rien ne change avant la réponse qui le dit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// Qui répond, l'adresse, les IA dans l'ordre des rangées ; sous ce qui vient d'avoir lieu.
    Porte {
        note: String,
        ias: Vec<Empreinte>,
        /// Celles de cet appareil qui peuvent passer par ce canevas.
        passent: Vec<String>,
    },
    /// Faire passer celle-ci : son identité.
    Passer(String),
    /// L'appareil qui répondait s'est éteint net.
    PrendreLaSuite,
    Ia(Ia),
    /// Une membrane de plus : ce qu'on tape, et celles qui se montrent.
    Chercher {
        ia: Ia,
        ecrit: String,
        montrees: Vec<(Id, Id)>,
    },
    Donner {
        ia: Ia,
        tableau: Id,
        membrane: Id,
    },
    Regler {
        ia: Ia,
        membrane: Id,
    },
    Reprendre(Ia),
}

fn question(titre: String, texte: String, choix: Vec<(String, Reponse)>) -> Question {
    Question {
        titre,
        texte,
        focus: choix.len() - 1,
        choix,
        ..Default::default()
    }
}

fn majuscule(dit: &str) -> String {
    let mut lettres = dit.chars();
    lettres.next().map_or_else(String::new, |c| {
        c.to_uppercase().chain(lettres).collect::<String>()
    })
}

impl Page {
    /// Cette réponse ouvre-t-elle quelque chose à une IA (LIRE-1) ?
    pub(crate) fn donne(&self, reponse: Reponse) -> bool {
        match self {
            Page::Donner { .. } => matches!(reponse, Reponse::Oui | LIRE),
            Page::Regler { .. } => reponse == Reponse::Oui,
            Page::Ia(ia) => ia.croisee() && matches!(reponse, Reponse::De(Famille::Reglage, _)),
            Page::PrendreLaSuite => reponse == Reponse::Oui,
            Page::Porte { .. } | Page::Passer(_) | Page::Chercher { .. } | Page::Reprendre(_) => {
                false
            }
        }
    }
}

impl GlucoseApp {
    pub(super) fn montrer_la_page(&mut self, page: Page) {
        let question = match &page {
            Page::Porte { note, .. } => {
                let note = note.clone();
                return self.montrer_la_porte_du_canevas(&note);
            }
            Page::PrendreLaSuite => question_de_la_suite(),
            Page::Passer(client_id) => match self.question_du_passage(client_id) {
                Some(question) => question,
                None => return self.montrer_la_porte_du_canevas(CHANGE_AILLEURS),
            },
            Page::Ia(ia) if ia.croisee() => self.question_des_reglages_croises(ia),
            Page::Ia(ia) => self.question_d_une_ia(ia),
            Page::Chercher { ia, ecrit, .. } => {
                let (question, page) = self.la_recherche(ia, ecrit);
                return self.demander(question, Suite::PorteDuCanevas(Box::new(page)));
            }
            Page::Donner {
                ia,
                tableau,
                membrane,
            } => self.question_de_plus(ia, tableau, membrane),
            Page::Regler { ia, membrane } => self.question_d_une_membrane(ia, membrane),
            Page::Reprendre(ia) => question(
                format!("Reprendre son accès à {} ?", ia.signature()),
                format!(
                    "Elle ne lira plus rien ici, sur aucun appareil. Pour revenir, elle devra redemander.{}",
                    self.si_hors_ligne()
                ),
                vec![
                    ("Reprendre".into(), Reponse::Oui),
                    ("Annuler".into(), Reponse::Annuler),
                ],
            ),
        };
        self.demander(question, Suite::PorteDuCanevas(Box::new(page)));
    }

    /// **La page d'une IA** : depuis la fenêtre, ou depuis sa marque.
    pub(in crate::app::porte_publique) fn montrer_une_ia_du_canevas(&mut self, cle: &Empreinte) {
        let ia = self.les_ia_du_canevas().iter().find(|ia| ia.cle == *cle);
        match ia.filter(|ia| !ia.reglages.is_empty()).cloned() {
            Some(ia) => self.montrer_la_page(Page::Ia(ia)),
            None => self.montrer_la_porte_du_canevas(CHANGE_AILLEURS),
        }
    }

    fn question_d_une_ia(&self, ia: &Ia) -> Question {
        let membranes = ses_membranes(ia);
        let depuis = ia.reglages.first().map_or(0, |(_, r)| r.depuis);
        let mut choix = Vec::new();
        let mut precisions = Vec::new();
        for (i, p) in membranes.iter().enumerate() {
            let rangee = Reponse::De(Famille::Membrane, i);
            let titre = self.dire_la_membrane(&p.tableau, &p.membrane);
            choix.push((majuscule(&titre), rangee));
            let texte = if p.ecrire { "lit et écrit" } else { "lit" };
            let precision = Precision {
                texte: texte.into(),
                ..Default::default()
            };
            precisions.push((rangee, precision));
        }
        choix.extend([
            ("Lui ouvrir une autre membrane…".to_string(), UNE_AUTRE),
            ("Montrer ce qu'elle a posé".into(), MONTRER),
            ("Lui reprendre son accès…".into(), REPRENDRE),
            ("Revenir".into(), Reponse::Annuler),
        ]);
        let texte = format!(
            "Elle {}. Accès donné {}, jusqu'à ce qu'il soit repris.\n\nCe qu'elle lit part chez {}.",
            self.dire_les_permis(membranes, Mode::Elle),
            le_jour(depuis, a_present()),
            ia.hote()
        );
        Question {
            precisions,
            ..question(ia.signature(), texte, choix)
        }
    }

    fn question_des_reglages_croises(&self, ia: &Ia) -> Question {
        let qui = ia.signature();
        let commun = self.dire_les_permis(&self.ce_que_tous_permettent(ia), Mode::Infinitif);
        let mut choix: Vec<(String, Reponse)> = (ia.reglages.iter().enumerate())
            .map(|(i, (_, r))| {
                let dit = majuscule(&self.dire_les_permis(&r.membranes, Mode::Infinitif));
                (dit, Reponse::De(Famille::Reglage, i))
            })
            .collect();
        choix.push(("Lui reprendre son accès…".into(), REPRENDRE));
        choix.push(("Plus tard".into(), Reponse::Annuler));
        question(
            format!("Deux réglages pour {qui}"),
            format!(
                "Ils ont été faits en même temps, sur deux appareils. En attendant ton choix, {qui} n'a que ce que les deux \
                 permettent : {commun}."
            ),
            choix,
        )
    }

    fn question_de_plus(&self, ia: &Ia, tableau: &str, membrane: &str) -> Question {
        let (qui, hote) = (ia.signature(), ia.hote());
        let titre = self.dire_la_membrane(tableau, membrane);
        let avec = avec(ia, tableau, membrane, true);
        let passe =
            (self.ce_qui_passerait(ia, &avec)).map_or_else(String::new, |p| format!("\n\n{p}"));
        question(
            format!("Donner aussi {titre} à {qui} ?"),
            format!(
                "Aujourd'hui, elle {}. Ce qu'elle lira dans {titre} part chez {hote}, et ne se reprend pas.{passe}",
                self.dire_les_permis(ses_membranes(ia), Mode::Elle)
            ),
            vec![
                (format!("Lire et écrire dans {titre}"), Reponse::Oui),
                (format!("Lire {titre} seulement"), LIRE),
                ("Annuler".into(), Reponse::Annuler),
            ],
        )
    }

    fn question_d_une_membrane(&self, ia: &Ia, membrane: &str) -> Question {
        let qui = ia.signature();
        let permis = ses_membranes(ia).iter().find(|p| p.membrane == membrane);
        let titre =
            permis.map_or_else(String::new, |p| self.dire_la_membrane(&p.tableau, membrane));
        let apprennent = "Tes autres appareils l'apprennent dès qu'ils sont en ligne.";
        // Rangée dans une autre qu'elle a aussi, la refermer ne la lui fermerait pas : le bouton ne se propose pas, et l'on dit pourquoi.
        let dehors = self.la_membrane_qui_la_porte(ia, membrane);
        let refermee = match &dehors {
            None => "Refermée, elle ne la lira plus ;".to_string(),
            Some(d) => format!("{titre} est rangée dans {d}, qu'elle a aussi : elle la garde tant que {d} lui reste ouverte ;"),
        };
        let (titre, texte, premier) = match permis.is_some_and(|p| p.ecrire) {
            true => (
                format!("{qui} ne fera plus que lire {titre} ?"),
                format!(
                    "Ce qu'elle y a écrit reste. {apprennent}{}",
                    self.si_hors_ligne()
                ),
                ("Lire seulement".to_string(), LIRE),
            ),
            false => {
                let avec = permis.map_or_else(Vec::new, |p| avec(ia, &p.tableau, membrane, true));
                let passe = (self.ce_qui_passerait(ia, &avec))
                    .map_or_else(String::new, |p| format!("\n\n{p}"));
                (
                    format!("{qui} lit {titre}"),
                    format!(
                        "Elle n'y écrit pas. {refermee} ce qu'elle a lu est déjà chez {}. {apprennent}{}{passe}",
                        ia.hote(),
                        self.si_hors_ligne()
                    ),
                    ("Y écrire aussi".to_string(), Reponse::Oui),
                )
            }
        };
        let mut choix = vec![premier];
        // La dernière ne se referme pas : ce serait reprendre l'accès, qui a sa propre question.
        if ses_membranes(ia).len() > 1 && dehors.is_none() {
            choix.push(("Ne plus la lui ouvrir".into(), FERMER));
        }
        choix.push(("Annuler".into(), Reponse::Annuler));
        question(titre, texte, choix)
    }

    /// Une autre membrane donnée à cette IA, et qui porte celle-ci ; son titre.
    fn la_membrane_qui_la_porte(&self, ia: &Ia, membrane: &str) -> Option<String> {
        let autres = ses_membranes(ia).iter().filter(|p| p.membrane != membrane);
        let porte = |p: &&Permis| {
            let seule = std::slice::from_ref(&p.membrane);
            self.store.portes_par(&p.tableau, seule).contains(membrane)
        };
        let p = autres.clone().find(porte)?;
        Some(self.dire_la_membrane(&p.tableau, &p.membrane))
    }

    /// Les membranes à ouvrir en plus : du même tableau, une IA ne travaille que sur un.
    fn la_recherche(&self, ia: &Ia, ecrit: &str) -> (Question, Page) {
        let racines: Vec<Id> = (ses_membranes(ia).iter())
            .map(|p| p.membrane.clone())
            .collect();
        let tableau = (ses_membranes(ia).first()).map_or_else(Id::new, |p| p.tableau.clone());
        let deja = self.store.portes_par(&tableau, &racines);
        let trouvees = self.les_membranes_cherchees(Some((&tableau, &deja)), ecrit);
        let rangee = |i| Reponse::De(Famille::Membrane, i);
        let mut choix: Vec<(String, Reponse)> = (trouvees.iter().enumerate())
            .map(|(i, t)| (t.titre.clone(), rangee(i)))
            .collect();
        let precisions = (trouvees.iter().enumerate())
            .map(|(i, t)| {
                let precision = Precision {
                    texte: t.ou.clone(),
                    ..Default::default()
                };
                (rangee(i), precision)
            })
            .collect();
        choix.push(("Revenir".into(), Reponse::Annuler));
        let suite = match (trouvees.is_empty(), ecrit.trim().is_empty()) {
            (false, _) => "Tape quelques lettres de son nom pour la trouver.",
            (true, true) => "Il n'y en a pas d'autre sur le tableau où elle travaille.",
            (true, false) => "Aucune membrane ne porte ces mots.",
        };
        let question = Question {
            titre: format!("Quelle membrane de plus pour {} ?", ia.signature()),
            texte: suite.into(),
            champ: Some(Champ {
                selection: Selection::all(ecrit),
                texte: ecrit.into(),
            }),
            clavier_au_toucher: true,
            choix,
            precisions,
            ..Default::default()
        };
        let page = Page::Chercher {
            ia: ia.clone(),
            ecrit: ecrit.into(),
            montrees: (trouvees.into_iter())
                .map(|t| (t.tableau, t.membrane))
                .collect(),
        };
        (question, page)
    }

    /// La liste suit son champ, à chaque image.
    pub(in crate::app::porte_publique) fn suivre_la_recherche_du_canevas(&mut self) {
        let Some((q, Suite::PorteDuCanevas(page))) = &self.ui.question else {
            return;
        };
        let (Page::Chercher { ia, ecrit, .. }, Some(champ)) = (&**page, &q.champ) else {
            return;
        };
        if champ.texte == *ecrit {
            return;
        }
        let champ = champ.clone();
        let (mut question, page) = self.la_recherche(ia, &champ.texte);
        question.champ = Some(champ);
        self.ui.question = Some((question, Suite::PorteDuCanevas(Box::new(page))));
        self.sonder();
    }

    /// **Sa réponse**, page après page. Échap revient d'une page, et ne change rien.
    pub(crate) fn repondre_a_la_porte_du_canevas(&mut self, page: Page, reponse: Reponse) {
        match (page, reponse) {
            (Page::Porte { ias, .. }, Reponse::De(Famille::IaDuCanevas, i)) => {
                if let Some(cle) = ias.get(i) {
                    self.montrer_une_ia_du_canevas(cle);
                }
            }
            (Page::Porte { passent, .. }, Reponse::De(Famille::IaAFairePasser, i)) => {
                if let Some(client_id) = passent.into_iter().nth(i) {
                    self.montrer_la_page(Page::Passer(client_id));
                }
            }
            (Page::Porte { .. }, _) => self.repondre_a_la_fenetre(reponse),
            (Page::Passer(client_id), Reponse::Oui) => self.faire_passer(client_id),
            (Page::Passer(_), _) => self.montrer_la_porte_du_canevas(""),
            (Page::PrendreLaSuite, _) => {
                if reponse == Reponse::Oui {
                    self.repondre_d_ici();
                }
                self.montrer_la_porte_du_canevas("");
            }
            (Page::Ia(ia), Reponse::De(Famille::Reglage, i)) => {
                let choisi = ia.reglages.get(i).map(|(_, r)| r.membranes.clone());
                self.changer_l_acces(&ia, choisi.unwrap_or_default());
            }
            (Page::Ia(ia), Reponse::De(Famille::Membrane, i)) => {
                if let Some(p) = ses_membranes(&ia).get(i) {
                    let membrane = p.membrane.clone();
                    self.montrer_la_page(Page::Regler { ia, membrane });
                }
            }
            (Page::Ia(ia), UNE_AUTRE) => self.montrer_la_page(Page::Chercher {
                ia,
                ecrit: String::new(),
                montrees: Vec::new(),
            }),
            (Page::Ia(ia), MONTRER) => self.montrer_ce_qu_a_pose(&ia.signature()),
            (Page::Ia(ia), REPRENDRE) => self.montrer_la_page(Page::Reprendre(ia)),
            (Page::Ia(_), _) => self.montrer_la_porte_du_canevas(""),
            (Page::Chercher { ia, montrees, .. }, Reponse::De(Famille::Membrane, i)) => {
                if let Some((tableau, membrane)) = montrees.into_iter().nth(i) {
                    self.montrer_la_page(Page::Donner {
                        ia,
                        tableau,
                        membrane,
                    });
                }
            }
            (
                Page::Donner {
                    ia,
                    tableau,
                    membrane,
                },
                Reponse::Oui | LIRE,
            ) => {
                if !self.est_une_membrane(&tableau, &membrane) {
                    return self.montrer_la_porte_du_canevas(
                        "Cette membrane n'est plus là : rien n'est donné.",
                    );
                }
                let membranes = avec(&ia, &tableau, &membrane, reponse == Reponse::Oui);
                self.changer_l_acces(&ia, membranes);
            }
            (Page::Regler { ia, membrane }, Reponse::Oui | LIRE | FERMER) => {
                self.regler_une_membrane(&ia, &membrane, reponse);
            }
            (Page::Reprendre(ia), Reponse::Oui) => self.reprendre_l_acces(&ia),
            (
                Page::Chercher { ia, .. }
                | Page::Donner { ia, .. }
                | Page::Regler { ia, .. }
                | Page::Reprendre(ia),
                _,
            ) => self.montrer_la_page(Page::Ia(ia)),
        }
    }

    /// Celle-ci se referme, ou se lit seulement, ou s'écrit aussi ; les autres restent.
    fn regler_une_membrane(&mut self, ia: &Ia, membrane: &str, reponse: Reponse) {
        let mut membranes = ses_membranes(ia).to_vec();
        // Rangée dans une autre depuis que la question s'est posée : elle se repose, et dit pourquoi.
        if reponse == FERMER && self.la_membrane_qui_la_porte(ia, membrane).is_some() {
            let (ia, membrane) = (ia.clone(), membrane.to_string());
            return self.montrer_la_page(Page::Regler { ia, membrane });
        }
        if reponse == FERMER {
            membranes.retain(|p| p.membrane != membrane);
        }
        for p in membranes.iter_mut().filter(|p| p.membrane == membrane) {
            p.ecrire = reponse == Reponse::Oui;
        }
        self.changer_l_acces(ia, membranes);
    }

    /// **Un réglage neuf**, à la place de ceux qu'on avait sous les yeux.
    fn changer_l_acces(&mut self, ia: &Ia, membranes: Vec<Permis>) {
        let note = match self.encore_telle(ia) {
            Some((_, premier)) if !membranes.is_empty() => {
                let fait = self.dire_les_permis(&membranes, Mode::Elle);
                let reglage = Reglage {
                    membranes,
                    ..premier.clone()
                };
                let partage = self.lancement.agents.partage.as_ref();
                let tenu = partage.and_then(|cp| cp.lien.registre());
                let ecrit = tenu.and_then(|mut t| t.regler(&ia.cle, &reglage, &ia.vus()));
                match ecrit {
                    None => "C'est trop de membranes pour un seul accès : rien n'a changé.".into(),
                    Some(ecrit) => format!("{} {fait}.{}", ia.signature(), pas_note(ecrit)),
                }
            }
            _ => CHANGE_AILLEURS.into(),
        };
        self.apres_un_changement(&note);
    }

    /// **« Reprendre »** : même changée ailleurs entre-temps, elle n'a plus rien.
    fn reprendre_l_acces(&mut self, ia: &Ia) {
        let partage = self.lancement.agents.partage.as_ref();
        let tenu = partage.and_then(|cp| cp.lien.registre());
        let ecrit = tenu.map(|mut t| t.reprendre(&ia.cle));
        let note = match ecrit {
            None => CHANGE_AILLEURS.into(),
            Some(ecrit) => format!(
                "{} n'a plus d'accès ici.{}",
                ia.signature(),
                pas_note(ecrit)
            ),
        };
        self.apres_un_changement(&note);
    }

    fn encore_telle<'a>(&self, ia: &'a Ia) -> Option<&'a (Empreinte, Reglage)> {
        let partage = self.lancement.agents.partage.as_ref()?;
        let ias = super::ias::lire(&*partage.lien.registre()?);
        ias.contains(ia).then(|| ia.reglages.first())?
    }

    fn apres_un_changement(&mut self, note: &str) {
        // La liste et les marques se relisent tout de suite, pas au tour suivant.
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            super::ce_que_dit_le_registre(cp);
        }
        self.montrer_la_porte_du_canevas(note);
        self.sonder();
    }
}

fn ses_membranes(ia: &Ia) -> &[Permis] {
    ia.reglages.first().map_or(&[], |(_, r)| &r.membranes)
}

/// Ses membranes, et celle-ci de plus, ou autrement.
fn avec(ia: &Ia, tableau: &str, membrane: &str, ecrire: bool) -> Vec<Permis> {
    let mut membranes = ses_membranes(ia).to_vec();
    membranes.retain(|p| p.membrane != membrane);
    membranes.push(Permis {
        tableau: tableau.into(),
        membrane: membrane.into(),
        ecrire,
    });
    membranes
}

fn pas_note(ecrit: Result<(), String>) -> String {
    ecrit.err().map_or_else(String::new, |e| {
        format!(" Le disque ne l'a pas noté ({e}) : garde Glucose ouvert jusqu'à ce que ce document soit relié.")
    })
}

fn question_de_la_suite() -> Question {
    question(
        "Répondre aux IA d'ici ?".into(),
        "L'autre appareil a pu écrire quelque chose sans avoir eu le temps de l'envoyer. Si une IA le refait, tu verras la même \
         note deux fois quand il reviendra."
            .into(),
        vec![
            ("Répondre d'ici".into(), Reponse::Oui),
            ("Attendre".into(), Reponse::Annuler),
        ],
    )
}
