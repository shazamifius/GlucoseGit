//! **`glucose_poser_page`** : une page web sur le tableau, sa capture et sa légende.

use super::decrit::boite_en_json;
use super::etabli::{demandee, placer, Etabli};
use super::{attention, domaines, Args};
use crate::agents::json::Json;
use crate::interactions::page::{legende_d_une_page, poser_une_page, Mise, Page};
use glucose_core::geometry::Rect;
use glucose_core::types::{BoardImage, DEFAULT_TEXT_CARD_WIDTH};

/// Une capture déjà confiée au document : la clé de ses octets, et ses dimensions.
pub(super) type Capture = (String, (f64, f64));

/// L'adresse que l'appel donne, si c'en est une du web.
pub(super) fn adresse_de<'a>(a: &Args<'a>) -> Result<&'a str, String> {
    let adresse = a.requis("adresse")?;
    if !crate::interactions::links::adresse_web(adresse) {
        return Err(format!(
            "« {adresse} » n'est pas une adresse http:// ou https://"
        ));
    }
    Ok(adresse)
}

impl Etabli<'_> {
    /// **Une page web** : sa capture, qui garde son adresse — le double-clic l'ouvre
    /// (`interactions::pick`) —, et sous elle un texte qui dit son titre et son adresse, où
    /// l'agent écrira ce qu'il y a lu.
    pub(super) fn agent_poser_page(
        &mut self,
        board: &str,
        a: &Args<'_>,
        capture: Option<Capture>,
    ) -> Result<Json, String> {
        let adresse = adresse_de(a)?;
        let voulus = self.domaines_voulus(a)?;
        let id = self.id_d_agent(a, "page");
        let legende = format!("{id}-texte");
        let largeur = a.taille("largeur")?.unwrap_or(DEFAULT_TEXT_CARD_WIDTH);
        let avec_image = capture.is_some();
        let page = Page {
            adresse,
            legende: legende_d_une_page(a.texte("titre"), adresse, a.texte("texte")),
            image: capture,
        };
        let mise = Mise::avec(self.mesurer(&page.legende, largeur)?, &page, largeur);
        let avant = self.boite_d_une_page(board, &id);
        let (dans, demandee) = (self.maison(a, avant.is_none()), demandee(a)?);
        let (boite, libre) = self
            .store
            .geste_d_agent(|s| {
                let p = placer(
                    s,
                    board,
                    (demandee, avant),
                    mise.taille(),
                    (dans, false),
                    &[&id, &legende],
                )?;
                let boite =
                    poser_une_page(s, board, (&id, &legende), (page, &mise), (p.x, p.y), dans)?;
                let photo = avec_image.then_some(id.as_str());
                let noeuds: Vec<&str> = photo.into_iter().chain([legende.as_str()]).collect();
                domaines::poser_les_domaines(s, board, &noeuds, &voulus)?;
                Ok((boite, p.libre))
            })
            .map_err(|r| r.to_string())?;
        let photo = avec_image.then(|| id.clone());
        Ok(attention(
            Json::objet([
                ("photo", Json::from(photo)),
                ("texte", Json::from(legende)),
                ("boite", boite_en_json(boite)),
            ]),
            libre,
        ))
    }

    /// La boîte d'une page déjà posée — sa photo, ou son texte seul.
    fn boite_d_une_page(&self, board: &str, id: &str) -> Option<Rect> {
        self.store
            .image(board, id)
            .map(BoardImage::rect)
            .or_else(|| self.boite_existante(board, &format!("{id}-texte")))
    }
}
