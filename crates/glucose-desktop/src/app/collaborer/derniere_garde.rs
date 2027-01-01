//! **La dernière garde d'un rideau fermé** (PARTAGE-4) : tout ce qui se confie au fil passe ici, écrit, juste avant d'être scellé.
//! Ce qui nomme un tableau d'ici ne part pas, et Glucose le dit : le filtre du noyau a alors un défaut.
//!
//! Les photos ont leur propre fil : elles ne nomment que des octets, jamais un tableau.

use super::CanevasPartage;
use crate::salle::lien::Ordre;
use glucose_core::store::noms_de_tableaux::nomme_un_tableau_d_ici;
use glucose_core::types::Project;

const RETENU: &str = "Glucose a retenu un envoi qui aurait parlé d'un rideau fermé : rien n'en est parti, et tout est \
                      encore ici. C'est un défaut de Glucose, signale-le.";

impl CanevasPartage {
    /// Confie au fil, sauf ce qui nommerait un tableau d'ici.
    pub(super) fn confier(&self, ordre: Ordre, projet: &Project) {
        let trop_dit = match &ordre {
            Ordre::Lettre { clair, .. } | Ordre::Curseur(clair) => {
                nomme_un_tableau_d_ici(clair, projet)
            }
            Ordre::Admin(_) | Ordre::Effacer => false,
        };
        match trop_dit {
            true => self.retenu.set(true),
            false => self.lien.envoyer(ordre),
        }
    }

    /// Un envoi a été retenu depuis la dernière fois.
    pub(in crate::app) fn dire_ce_qui_est_retenu(&self) -> Option<String> {
        self.retenu.take().then(|| RETENU.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::super::{signature::Qui, Entree};
    use super::*;
    use crate::app::GlucoseApp;
    use crate::salle::lien;
    use glucose_core::curtain_model::CurtainOwner;
    use glucose_core::salle::code::Code;
    use glucose_core::salle::lettre::Corps;
    use glucose_core::store::journal::Main;
    use glucose_core::types::Annotation;

    /// **Une lettre, puis un curseur, qui nommeraient un rideau fermé ne partent pas**, et il l'apprend une fois ; ce qui n'en
    /// cite le nom qu'au milieu d'une phrase part comme le reste.
    #[test]
    fn garde_536_ce_qui_nomme_un_rideau_ferme_ne_part_pas() {
        let mut app = GlucoseApp::new();
        let (lien, _nouvelles, confies) = lien::a_l_ecoute();
        let (code, qui) = (Code::neuf([7; 32]), Qui::d_epreuve("a7", "Alice", 0));
        let objets = std::sync::Arc::clone(&app.disque.objets);
        let cp = CanevasPartage::neuf(lien, code, qui, Entree::Dedans, objets);
        app.lancement.agents.partage = Some(cp);
        let main = app.store.project.active_board_id.clone();
        let m = Annotation::membrane("M", 0.0, 0.0, 400.0, 300.0);
        app.store.add_annotation(&main, m);
        assert!(app.store.partager_ce_canevas("a7"));
        let elle = CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        let ici = app.store.creer_un_rideau("M", elle, 1).expect("un rideau");
        app.faire_partir();
        assert!(confies.try_iter().count() > 0, "le reste est parti");
        assert_eq!(app.dire_les_rideaux(), None);

        let ecrit = |app: &mut GlucoseApp, geste: &str, texte: String| {
            (app.store).partager_un_ecrit(Main::Humain, geste.into(), texte);
            app.faire_partir();
        };
        ecrit(&mut app, "a7-1", format!("dans {ici}, un mot"));
        assert_eq!(confies.try_iter().count(), 1);
        assert_eq!(app.dire_les_rideaux(), None);

        ecrit(&mut app, &ici, "un mot".into());
        assert_eq!(confies.try_iter().count(), 0, "retenue");
        assert_eq!(app.dire_les_rideaux().as_deref(), Some(RETENU));
        assert_eq!(app.dire_les_rideaux(), None, "une fois");

        let cp = app.lancement.agents.partage.as_ref().unwrap();
        let curseur = Corps::Curseur {
            tableau: ici,
            x: 0.0,
            y: 0.0,
        };
        let clair = cp.qui.lettre(Main::Humain, curseur).ecrire();
        cp.confier(Ordre::Curseur(clair), &app.store.project);
        assert_eq!(confies.try_iter().count(), 0, "retenu");
        assert_eq!(app.dire_les_rideaux().as_deref(), Some(RETENU));
    }
}
