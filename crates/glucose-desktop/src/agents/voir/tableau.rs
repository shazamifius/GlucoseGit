//! **Voir un tableau, ou une membrane, d'un coup** (MCP-VOIR-2, fiche 593) : l'image que l'humain a sous les yeux, réduite à
//! ce qu'un modèle lit. Une IA qui range ne pouvait vérifier son travail qu'en ouvrant une copie du document.
//!
//! C'est l'export en image ([`crate::persist::export::png`]), sur un fil, avec un moteur à lui : la boucle ne fait que copier le
//! document. La réponse dit **où** l'on est : le coin de l'image en unités du canevas, et les pixels que vaut une unité.

use super::taille_pour;
use crate::agents::executer::boite_en_json;
use crate::agents::json::Json;
use crate::agents::{protocole, Demande};
use crate::app::GlucoseApp;
use crate::persist::export::png::{vue_reduite, Peintre, Scene};

impl GlucoseApp {
    /// **Une IA demande à voir un tableau** : la scène se prépare ici, et se dessine sur un fil, qui répond.
    pub(super) fn montrer_un_tableau(&mut self, d: Demande) {
        let scene = self.scene_demandee(&d.appel.arguments);
        let peintre = self.peintre_de_l_export();
        let (appel, reponse) = (d.appel.clone(), d.reponse.clone());
        let fil = std::thread::Builder::new()
            .name("glucose-voir".into())
            .spawn(move || {
                let texte = match scene.and_then(|s| dessiner(s, peintre)) {
                    Ok((dit, png)) => protocole::reponse_d_image(&appel, &dit, &png, "image/png"),
                    Err(e) => protocole::reponse_d_outil(&appel, Err(e)),
                };
                let _ = reponse.send(texte);
            });
        if let Err(e) = fil {
            let issue = Err(format!(
                "Glucose n'a pas pu ouvrir un fil pour dessiner : {e}"
            ));
            let _ = d.reponse.send(protocole::reponse_d_outil(&d.appel, issue));
        }
    }

    fn scene_demandee(&self, a: &Json) -> Result<Scene, String> {
        let texte = |cle| a.get(cle).and_then(Json::as_str);
        let tableau = texte("tableau").unwrap_or(self.store.active_board_id());
        let cote = super::cote_voulu(a);
        let grand = |entiere| {
            let (l, h) = taille_pour(entiere, cote);
            l.max(h)
        };
        vue_reduite(self, (tableau, texte("dans")), grand).ok_or_else(|| match texte("dans") {
            Some(m) => format!("« {m} » n'est pas une membrane de ce tableau"),
            None => format!("le tableau « {tableau} » est vide, ou n'existe pas"),
        })
    }
}

fn dessiner(scene: Scene, peintre: Peintre) -> Result<(Json, Vec<u8>), String> {
    let (cadre, echelle) = scene.cadre();
    let n = |x: u32| Json::Nombre(f64::from(x));
    let dit = Json::objet([
        ("largeur", n(scene.largeur)),
        ("hauteur", n(scene.hauteur)),
        ("montre", boite_en_json(cadre)),
        (
            "pixels_par_unite",
            Json::Nombre((echelle * 1e4).round() / 1e4),
        ),
    ]);
    let png = (scene.en_png(peintre)).map_err(|e| format!("ce tableau ne se dessine pas : {e}"))?;
    Ok((dit, png))
}

#[cfg(test)]
mod tests;
