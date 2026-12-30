//! **🐞 492 — un disque qui ne répond plus** : une clé retirée en pleine écriture, un dossier réseau coupé. Il ne refuse rien, il se
//! tait, et la fermeture l'attendait pour toujours. Elle l'attend maintenant un moment, puis le demande
//! ([`crate::persist::close`]).
//!
//! La fin de la session, elle, l'attend encore : personne n'est là pour répondre, et le système a sa propre limite.

use super::Ecriture;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

/// **Ce qu'on laisse au disque avant de demander** : assez pour une clé lente, et bien avant que le système dise la fenêtre
/// figée ([`crate::persist::attention::FIGEE`]).
#[cfg(not(test))]
fn patience() -> Duration {
    Duration::from_secs(1)
}

/// Une suite qui tient la machine ralentit le disque : aucune épreuve ne doit le croire muet, sauf celles qui le demandent.
#[cfg(test)]
fn patience() -> Duration {
    PRESSE.with(|p| match p.get() {
        true => Duration::from_millis(50),
        false => Duration::from_secs(60),
    })
}

#[cfg(test)]
std::thread_local! {
    /// Cette épreuve veut qu'un disque retenu se dise muet aussitôt.
    static PRESSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Ecriture {
    /// Tout ce qui est confié est-il sur le disque ? `None` : il ne répond pas.
    pub fn repond_a_temps(&self) -> Option<Result<(), String>> {
        match self.synchroniser_plus_tard().recv_timeout(patience()) {
            Ok(reponse) => Some(reponse),
            Err(RecvTimeoutError::Timeout) => None,
            // Le fil d'écriture est tombé : `synchroniser` sait le dire, et ne l'attend pas.
            Err(RecvTimeoutError::Disconnected) => Some(self.synchroniser()),
        }
    }

    /// **La quitte sans l'attendre** : son fil reste au disque, et finit avec Glucose. Le fichier reste, un brouillon aussi.
    pub fn laisser(self) {
        self.scribe.laisser();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::GlucoseApp;
    use crate::persist::close::{Apres, Ensuite};
    use crate::persist::disque::tests::{application, dossier, image_suivante, noter, rouvrir};
    use crate::ui::question::Reponse;
    use std::path::PathBuf;
    use std::sync::mpsc::{channel, Sender};

    /// Un document nommé, une note sur le disque, une autre que le disque n'a pas : il se tait, jusqu'à un mot sur ce qui est
    /// rendu — ou vingt secondes : une épreuve qui l'attendrait tombe au lieu de rester là.
    fn muet(nom: &str) -> (GlucoseApp, PathBuf, PathBuf, Sender<()>) {
        let d = dossier(nom);
        let chemin = d.join("carnet.glucose");
        let mut app = application(&d);
        noter(&mut app, "avant", "écrite");
        app.save_to(chemin.clone());
        image_suivante(&mut app);
        let retenu = app.disque.ecriture.as_ref().expect("un fichier").retenir();
        let (relache, mot) = channel();
        std::thread::spawn(move || {
            let _ = mot.recv_timeout(Duration::from_secs(20));
            drop(retenu);
        });
        noter(&mut app, "apres", "pas encore");
        PRESSE.set(true);
        (app, d, chemin, relache)
    }

    fn il_se_tait(app: &GlucoseApp) -> bool {
        (app.ui.question.as_ref()).is_some_and(|(q, _)| q.titre == "Le disque ne répond pas")
    }

    /// **La croix demande au lieu de figer** ; « Réessayer » redemande tant qu'il se tait, et ferme dès qu'il répond, tout écrit.
    #[test]
    fn bug_492_un_disque_muet_ne_fige_pas_la_fermeture() {
        let (mut app, d, chemin, relache) = muet("muet-492");
        app.fermer_puis(Apres::Quitter);
        assert!(il_se_tait(&app), "la question vient");
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert!(il_se_tait(&app), "elle revient");
        assert!(!app.ui.fermer_la_fenetre && app.disque.ecriture.is_some());

        PRESSE.set(false);
        relache.send(()).expect("il se taisait encore");
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert!(app.ui.fermer_la_fenetre, "il a répondu : Glucose se ferme");
        let relue = rouvrir(&d, &chemin);
        let ecrites = &relue.store.project.boards[0].annotations;
        assert!(ecrites.iter().any(|a| a.id() == "apres"), "tout est écrit");
    }

    /// **« Quitter quand même » n'attend plus personne**, et le document reste sur le disque.
    #[test]
    fn bug_492_quitter_quand_meme_n_attend_pas_le_disque() {
        let (mut app, _d, chemin, relache) = muet("muet-492-quitter");
        app.fermer_puis(Apres::Quitter);
        app.repondre_a_la_question(Some(Reponse::Non));
        assert!(app.ui.fermer_la_fenetre);
        app.finir();
        assert!(chemin.exists());
        relache.send(()).expect("il se taisait encore");
    }

    /// Ouvrir un autre document non plus : il s'ouvre, l'ancien reste où il est.
    #[test]
    fn bug_492_ouvrir_un_autre_document_n_attend_pas_le_disque() {
        let (mut app, d, chemin, relache) = muet("muet-492-ouvrir");
        let autre = d.join("autre.glucose");
        std::fs::copy(&chemin, &autre).unwrap();
        app.laisser_puis(Ensuite::Ouvrir(autre.clone()));
        assert!(il_se_tait(&app), "la question vient");
        app.repondre_a_la_question(Some(Reponse::Oui));
        assert!(il_se_tait(&app), "elle revient");
        app.repondre_a_la_question(Some(Reponse::Non));
        assert_eq!(app.project_path.as_deref(), Some(autre.as_path()));
        relache.send(()).expect("il se taisait encore");
    }
}
