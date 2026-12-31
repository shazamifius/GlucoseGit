//! **À 100 %, ou aux originaux** (fiche 207 ; demande du 15/10, fiche 71 : « d'accord avec le
//! système qui permettrait à l'utilisateur de TOUJOURS CHOISIR »).
//!
//! À 100 %, une unité du canevas fait un pixel : l'image est le tableau tel qu'on le voit. Mais
//! une photo de quatre mille pixels se pose à six cents unités (`taille_posee`) : à 100 %, elle
//! en perd six sur sept. **Aux originaux**, l'image s'agrandit juste assez pour que la photo la
//! plus serrée sorte pixel pour pixel — le reste s'agrandit avec elle, net, puisque Glucose le
//! dessine. Aucune autre taille n'a de sens à proposer : c'est la seule au-delà de laquelle plus
//! aucun pixel d'une photo n'apparaît.
//!
//! **La question ne se pose que si la réponse change quelque chose** : un tableau sans photo, ou
//! dont aucune n'est réduite, s'exporte à 100 % sans rien demander. Elle dit les deux tailles en
//! pixels, puisque c'est là ce qu'on choisit.

use super::{Scene, ECHELLE};
use crate::app::GlucoseApp;
use crate::ui::question::{Precision, Question, Reponse, Suite};
use std::path::PathBuf;

/// Le rang de chaque réponse.
const CENT: usize = 0;
const ORIGINAUX: usize = 1;

/// **L'échelle des originaux** de cette scène : celle où sa photo la plus serrée sort pixel pour
/// pixel ([`glucose_core::store::Store::la_photo_la_plus_serree`]) ; jamais moins que 100 %.
pub fn echelle_des_originaux(scene: &Scene) -> f64 {
    scene.store.la_photo_la_plus_serree().max(ECHELLE)
}

/// **La taille aux originaux**, si elle n'est pas celle à 100 % — sinon il n'y a rien à choisir.
pub fn aux_originaux(scene: &Scene) -> Option<(u32, u32)> {
    let taille = scene.taille_a(echelle_des_originaux(scene));
    (taille != (scene.largeur, scene.hauteur)).then_some(taille)
}

/// « 1192 × 843 pixels », comme l'export le dit en finissant.
fn en_pixels((largeur, hauteur): (u32, u32)) -> Precision {
    Precision {
        texte: format!("{largeur} × {hauteur} pixels"),
        introuvable: false,
        eclats: Vec::new(),
        rails: Vec::new(),
        groupe: None,
        dessous: false,
        tuile: None,
    }
}

/// **La question** : les deux tailles, chacune dite en pixels à droite de son nom, et
/// « Annuler ». Entrée donne 100 %, la taille de toujours.
pub fn question(cent: (u32, u32), originaux: (u32, u32)) -> Question {
    Question {
        titre: "Exporter en image".into(),
        texte: "Une photo y est montrée plus petite que ses pixels. À 100 %, l'image est le \
                tableau tel qu'on le voit ; aux originaux, chaque photo garde tous les siens, et \
                le reste s'agrandit avec elle."
            .into(),
        choix: vec![
            ("À 100 %".into(), Reponse::Choix(CENT)),
            ("Aux originaux".into(), Reponse::Choix(ORIGINAUX)),
            ("Annuler".into(), Reponse::Annuler),
        ],
        precisions: vec![
            (Reponse::Choix(CENT), en_pixels(cent)),
            (Reponse::Choix(ORIGINAUX), en_pixels(originaux)),
        ],
        ..Default::default()
    }
}

impl GlucoseApp {
    /// **Demande la taille** de l'image qu'on exporte à `chemin`.
    pub(crate) fn demander_la_taille(
        &mut self,
        chemin: PathBuf,
        scene: &Scene,
        originaux: (u32, u32),
    ) {
        let cent = (scene.largeur, scene.hauteur);
        self.demander(question(cent, originaux), Suite::ExporterEnImage(chemin));
    }

    /// **La réponse** : l'image se dessine à la taille choisie. Le tableau se relit à ce
    /// moment-là — une IA a pu le changer pendant la question.
    pub(crate) fn exporter_a_la_taille(&mut self, chemin: PathBuf, reponse: Reponse) {
        let Reponse::Choix(rang @ (CENT | ORIGINAUX)) = reponse else {
            return;
        };
        let Some(scene) = self.scene_a_exporter() else {
            return;
        };
        let scene = if rang == ORIGINAUX {
            let echelle = echelle_des_originaux(&scene);
            scene.a_l_echelle(echelle)
        } else {
            scene
        };
        self.lancer_l_image(scene, chemin);
    }
}
