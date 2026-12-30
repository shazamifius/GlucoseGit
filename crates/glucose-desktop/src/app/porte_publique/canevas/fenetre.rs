//! **« La porte de ce canevas »** (fiches 637 § 5 et 648) : quel appareil répond à ses IA, son adresse, et qui y a un accès. Elle ne
//! se montre que si la salle sait tenir un registre : devant le relais d'avant, rien de plus à l'écran.

use super::mots::Mode;
use super::reglages::Page;
use crate::agents::publique::accords::le_jour;
use crate::agents::publique::lien::canevas::Tour;
use crate::agents::publique::Adresses;
use crate::app::agents::a_present;
use crate::app::porte_publique::liste::sous_la_note;
use crate::app::GlucoseApp;
use crate::plateforme::politique::Sortie;
use crate::salle::lien::registre::{Fraicheur, Lecture};
use crate::ui::question::{Famille, Question, Reponse, Suite};

const COPIER: Reponse = Reponse::Choix(0);
const REPONDRE: Reponse = Reponse::Choix(1);
const REPARTIR: Reponse = Reponse::Choix(2);

/// Une ligne du registre d'ici ne se lit plus, et la salle ne l'a pas guérie.
const ICI_ABIMEE: &str =
    "Sur cet appareil, une partie de la liste des accès ne se lit plus : par ici, aucune IA n'entre. Tu peux repartir de ce que \
     la salle garde. Si tu avais repris un accès hors ligne et qu'il n'était jamais parti, il reviendrait : regarde ensuite la liste.";
const SALLE_ABIMEE: &str =
    "La salle garde un accès qui ne se lit pas : aucune IA n'entre, tant que tu n'as pas changé les codes de ce canevas.";

/// **Qui répond**, tel que l'écran le dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum QuiRepond {
    Fermee,
    /// Aucun accès ne se lit ici : la porte est laissée à un appareil qui les lit.
    NeSaitPas,
    Ici,
    UnAutre,
    /// Celui qui répondait s'est éteint sans rendre la porte.
    PlusPersonne,
    Prise,
    SeRelie,
    PasJoignable,
    UneAutreFenetre,
    RelaisDAvant,
}

impl QuiRepond {
    pub(super) fn dit(self) -> &'static str {
        match self {
            QuiRepond::Fermee => "Aucune IA n'a d'accès à ce canevas : sa porte s'ouvre quand tu copies son adresse.",
            QuiRepond::NeSaitPas => "Cet appareil ne répond pas aux IA de ce canevas.",
            QuiRepond::Ici => "Cet appareil répond aux IA de ce canevas.",
            QuiRepond::UnAutre => {
                "Un autre appareil répond aux IA de ce canevas. Celui-ci peut prendre la suite quand l'autre fermera Glucose."
            }
            QuiRepond::PlusPersonne => "L'appareil qui répondait s'est éteint. Les IA attendent.",
            QuiRepond::Prise => "Un autre Glucose, qui se présente comme celui-ci, répond aux IA de ce canevas.",
            QuiRepond::SeRelie => "La porte de ce canevas se relie…",
            QuiRepond::PasJoignable => {
                "Ce canevas n'est pas joignable : les IA attendent qu'il le soit."
            }
            QuiRepond::UneAutreFenetre => {
                "Une autre fenêtre de Glucose est ouverte sur cet appareil : la porte de ce canevas s'ouvre quand il n'y en a qu'une."
            }
            QuiRepond::RelaisDAvant => {
                "Le relais ne sait pas encore choisir entre deux appareils : la porte de ce canevas attend."
            }
        }
    }

    fn peut_repondre(self) -> bool {
        matches!(
            self,
            QuiRepond::UnAutre | QuiRepond::PlusPersonne | QuiRepond::Prise
        )
    }
}

impl GlucoseApp {
    /// Ce canevas a-t-il une porte à lui ? On l'administre, et la salle a dit qu'elle tient un registre.
    pub(in crate::app) fn le_canevas_a_sa_porte(&self) -> bool {
        let partage = self.lancement.agents.partage.as_ref();
        partage.is_some_and(|cp| cp.porte.registre_vu || !self.les_ia_du_canevas().is_empty())
    }

    pub(super) fn qui_repond(&self) -> QuiRepond {
        let agents = &self.lancement.agents;
        let Some(cp) = agents.partage.as_ref() else {
            return QuiRepond::Fermee;
        };
        let a_jour = cp
            .lien
            .registre()
            .is_some_and(|t| t.fraicheur() == Fraicheur::AJour);
        let ias = self.les_ia_du_canevas();
        let un_acces = ias.iter().any(|ia| !ia.reglages.is_empty());
        match cp.porte.tour() {
            _ if !self.canevas_relie() => QuiRepond::PasJoignable,
            Some(Tour::Ici) => QuiRepond::Ici,
            Some(Tour::Ailleurs { present: true }) => QuiRepond::UnAutre,
            Some(Tour::Ailleurs { present: false }) => QuiRepond::PlusPersonne,
            Some(Tour::Prise) => QuiRepond::Prise,
            Some(Tour::RelaisDAvant) => QuiRepond::RelaisDAvant,
            None if !cp.porte.demandee && ias.is_empty() => QuiRepond::Fermee,
            None if !cp.porte.demandee && !un_acces => QuiRepond::NeSaitPas,
            None if agents.porte_d_un_autre.is_some() => QuiRepond::UneAutreFenetre,
            Some(Tour::Inconnu) | None if a_jour => QuiRepond::SeRelie,
            Some(Tour::Inconnu) | None => QuiRepond::PasJoignable,
        }
    }

    /// La même phrase, là où la porte de cet appareil se montre.
    pub(in crate::app::porte_publique) fn qui_repond_au_canevas(&self) -> &'static str {
        self.qui_repond().dit()
    }

    /// L'adresse de ce canevas, la même sur chacun des appareils qui l'administrent.
    pub(in crate::app::porte_publique) fn adresse_du_canevas(&self) -> Option<String> {
        let partage = self.lancement.agents.partage.as_ref()?;
        let adresse = partage.code.porte()?.adresse();
        Some(Adresses::nouvelles(&self.le_relais().ok()?, &adresse).mcp())
    }

    /// **« La porte de ce canevas… »**, sous ce qui vient d'avoir lieu.
    pub(in crate::app) fn montrer_la_porte_du_canevas(&mut self, note: &str) {
        if self.coupe_par_l_organisation(Sortie::IaDuNuage) || !self.le_canevas_a_sa_porte() {
            return;
        }
        let (question, page) = self.la_fenetre_du_canevas(note);
        self.demander(question, Suite::PorteDuCanevas(Box::new(page)));
    }

    fn la_fenetre_du_canevas(&self, note: &str) -> (Question, Page) {
        let ias = self.les_ia_du_canevas();
        let lisibles: Vec<_> = ias.iter().filter(|ia| !ia.reglages.is_empty()).collect();
        let partage = self.lancement.agents.partage.as_ref();
        let tenu = partage.and_then(|cp| cp.lien.registre());
        let (lecture, a_jour, en_route) = tenu.map_or((Lecture::Entiere, false, false), |t| {
            let a_jour = t.fraicheur() == Fraicheur::AJour;
            (t.lecture(), a_jour, !t.en_route().is_empty())
        });
        let qui = self.qui_repond();
        let mut texte = vec![qui.dit().to_string()];
        match lecture {
            Lecture::Entiere => {}
            Lecture::IciAbimee => texte.push(ICI_ABIMEE.into()),
            Lecture::SalleAbimee => texte.push(SALLE_ABIMEE.into()),
        }
        if let Some(adresse) = self.adresse_du_canevas() {
            texte.push(format!(
                "Son adresse, la même sur chaque appareil qui l'administre :\n{adresse}\n\nAjoute-la à ton IA : la question \
                 de son accès se pose sur l'appareil qui répond."
            ));
        }
        if lecture == Lecture::Entiere {
            texte.push(self.dire_ses_ia(ias.len() - lisibles.len()));
        }
        if en_route {
            texte.push(match self.canevas_relie() {
                true => "Un changement part vers tes autres appareils…".into(),
                false => "Un changement n'est pas encore parti : tes autres appareils l'apprendront quand celui-ci se \
                          reliera."
                    .into(),
            });
        }
        let mut choix = Vec::new();
        if lecture == Lecture::IciAbimee && a_jour {
            choix.push(("Repartir de ce que la salle garde".to_string(), REPARTIR));
        }
        if qui.peut_repondre() {
            choix.push(("Répondre d'ici".into(), REPONDRE));
        }
        choix.push(("Copier l'adresse de ce canevas".into(), COPIER));
        for (i, ia) in lisibles.iter().enumerate() {
            let rangee = Reponse::De(Famille::IaDuCanevas, i);
            choix.push((format!("{}…", ia.signature()), rangee));
        }
        let passent = self.celles_qui_peuvent_passer();
        for (i, a) in passent.iter().enumerate() {
            let rangee = Reponse::De(Famille::IaAFairePasser, i);
            choix.push((
                format!("Faire passer {} par ce canevas…", a.signature()),
                rangee,
            ));
        }
        choix.push(("Fermer".into(), Reponse::Annuler));
        let question = Question {
            titre: "La porte de ce canevas".into(),
            texte: sous_la_note(note, texte.join("\n\n")),
            focus: choix.len() - 1,
            choix,
            ..Default::default()
        };
        let page = Page::Porte {
            note: note.to_string(),
            ias: lisibles.iter().map(|ia| ia.cle).collect(),
            passent: passent.into_iter().map(|a| a.client_id).collect(),
        };
        (question, page)
    }

    /// Ses IA, une par ligne ; `muettes` : combien ont un accès que ce Glucose ne sait pas lire.
    fn dire_ses_ia(&self, muettes: usize) -> String {
        let maintenant = a_present();
        let mut lignes: Vec<String> = (self.les_ia_du_canevas().iter())
            .filter_map(|ia| {
                let (_, r) = ia.reglages.first()?;
                let fait = match ia.croisee() {
                    true => "deux réglages se croisent, à toi de choisir".into(),
                    false => self.dire_les_permis(&r.membranes, Mode::Elle),
                };
                let depuis = le_jour(r.depuis, maintenant);
                Some(format!(
                    "• {} : {fait} (accès donné {depuis})",
                    ia.signature()
                ))
            })
            .collect();
        if muettes > 0 {
            lignes.push(
                "• Un accès donné par un Glucose plus récent ne se lit pas ici : mets celui-ci à jour.".into(),
            );
        }
        match lignes.is_empty() {
            true => "Aucune IA n'y a encore d'accès.".into(),
            false => format!("Y ont un accès :\n{}", lignes.join("\n")),
        }
    }

    /// **La fenêtre ouverte dit toujours la porte d'à présent**, comme celle de l'appareil.
    pub(in crate::app::porte_publique) fn redire_la_porte_du_canevas(&mut self) {
        let Some((q, Suite::PorteDuCanevas(page))) = &self.ui.question else {
            return;
        };
        let Page::Porte { note, .. } = &**page else {
            return;
        };
        let (mut neuve, page) = self.la_fenetre_du_canevas(note);
        if neuve.choix == q.choix && neuve.texte == q.texte {
            return;
        }
        // Les rangées n'ont pas bougé : l'évidence reste où il l'a mise.
        if neuve.choix == q.choix {
            neuve = Question {
                texte: neuve.texte,
                ..q.clone()
            };
        }
        self.ui.question = Some((neuve, Suite::PorteDuCanevas(Box::new(page))));
        self.sonder();
    }

    /// Sa réponse à la fenêtre.
    pub(super) fn repondre_a_la_fenetre(&mut self, reponse: Reponse) {
        match reponse {
            COPIER => {
                let (Ok(note) | Err(note)) = self.copier_l_adresse_du_canevas();
                self.montrer_la_porte_du_canevas(&note);
            }
            REPONDRE if self.qui_repond() == QuiRepond::PlusPersonne => {
                self.montrer_la_page(Page::PrendreLaSuite);
            }
            REPONDRE => {
                self.repondre_d_ici();
                self.montrer_la_porte_du_canevas("");
            }
            REPARTIR => {
                let partage = self.lancement.agents.partage.as_ref();
                let tenu = partage.and_then(|cp| cp.lien.registre());
                let fait = tenu.map_or(Ok(()), |mut t| t.repartir_de_la_salle());
                let note = match fait {
                    Ok(()) => {
                        "La liste des accès vient de la salle. Regarde qui y est.".to_string()
                    }
                    Err(e) => format!("Rien n'a changé : {e}."),
                };
                self.montrer_la_porte_du_canevas(&note);
            }
            _ => {}
        }
    }

    /// Copier l'adresse ouvre la porte : l'IA qui la reçoit doit pouvoir demander.
    pub(super) fn copier_l_adresse_du_canevas(&mut self) -> Result<String, String> {
        let adresse = self.adresse_du_canevas();
        let adresse = adresse.ok_or("Le relais n'est pas joignable : rien n'est copié.")?;
        crate::interactions::presse_papiers::ouvrir()
            .and_then(|mut a| a.ecrire(adresse))
            .map_err(|e| format!("L'adresse ne s'est pas copiée ({e})."))?;
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            cp.porte.demandee = true;
        }
        Ok("Adresse copiée : ajoute-la à ton IA.".into())
    }

    /// **« Répondre d'ici ».** Prise par un autre Glucose, la porte ne se rouvre que par ce clic.
    pub(super) fn repondre_d_ici(&mut self) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if cp.porte.tour() == Some(Tour::Prise) {
            cp.porte.porte = None;
        } else if let Some(porte) = &cp.porte.porte {
            porte.repondre_d_ici();
        }
        self.sonder();
    }
}
