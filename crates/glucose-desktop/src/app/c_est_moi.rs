//! **« C'est moi »** (fiche 708) : tenir le doigt sur une trouvaille de « Chercher », ou le clic droit, demande si la main qui l'a écrite
//! est la sienne. Oui, et son nom se lit « Toi » partout sur cet appareil, et ce qu'elle a écrit n'attend plus d'être lu.

use crate::app::GlucoseApp;
use crate::commandes::palette::{But, Etat};
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::persist::histoire::Auteur;

impl GlucoseApp {
    /// **Cette main est-elle celle de la personne ?** Le nom qu'elle s'est donné ici, ou un appareil qu'elle a reconnu.
    pub(crate) fn est_moi(&self, a: &Auteur) -> bool {
        let nom = self.store.proprietaire.as_deref();
        !a.agent && (nom == Some(a.nom.as_str()) || self.disque.recents.moi.est(a))
    }

    /// L'autre personne qui a écrit cette trouvaille, s'il y en a une à reconnaître, ou à oublier.
    pub(crate) fn main_a_reconnaitre(&self, etat: &Etat, rang: usize) -> Option<Auteur> {
        let t = etat
            .trouves
            .get(rang)
            .filter(|_| etat.but == But::Chercher)?;
        let mains = self.vu().journal.provenances.get(&t.tableau)?;
        let main = mains.get(t.id.as_ref()?)?.derniere_main()?;
        let son_nom_d_ici = self.store.proprietaire.as_deref() == Some(main.nom.as_str());
        (!main.agent && !son_nom_d_ici).then(|| main.clone())
    }

    pub(crate) fn demander_si_c_est_moi(&mut self, main: Auteur, cherche: String) {
        let nom = &main.nom;
        let (titre, texte, oui) = match self.disque.recents.moi.est(&main) {
            false => (
                format!("« {nom} », c'est toi ?"),
                "Ses mots se liront « Toi » sur cet appareil. Cela ne part nulle part.",
                "C'est moi",
            ),
            true => (
                format!("« {nom} » se lit « Toi »"),
                "Tu l'as reconnu pour un de tes appareils.",
                "Ce n'est pas moi",
            ),
        };
        let question = Question {
            titre,
            texte: texte.into(),
            choix: vec![
                (oui.into(), Reponse::Oui),
                ("Annuler".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(
            question,
            Suite::CEstMoi {
                main: main.id,
                cherche,
            },
        );
    }

    /// Sa réponse ; puis la recherche revient, telle qu'elle était.
    pub(crate) fn repondre_si_c_est_moi(&mut self, (main, cherche): (u64, String), oui: bool) {
        let mut rate = None;
        if oui {
            rate = self.disque.recents.moi.basculer(main).err();
            self.non_lus.a_refaire();
        }
        self.ouvrir_la_palette(But::Chercher);
        if let Some((q, _)) = &mut self.ui.question {
            q.champ = Some(Champ {
                selection: glucose_core::text::Selection::all(&cherche),
                texte: cherche,
            });
        }
        self.suivre_la_palette();
        // Ce qui ne s'écrit pas se dit là où l'on regarde.
        if let (Some(e), Some((q, _))) = (rate, &mut self.ui.question) {
            q.texte = format!("Retenu jusqu'à la fermeture de Glucose : {e}");
        }
    }
}
