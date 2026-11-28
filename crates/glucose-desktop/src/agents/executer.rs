//! **Ce que fait chaque outil**, dans la boucle de Glucose — le seul fil qui touche au document.
//!
//! Chaque outil lit ses arguments, mesure ce que le noyau ne sait pas mesurer (la hauteur d'un
//! texte, les dimensions d'une capture), puis confie l'écriture au noyau en **un** geste
//! ([`glucose_core::store::Store::geste_d_agent`] : AGENT-1, AGENT-2). Ce qu'il rend est du
//! JSON que le modèle lit ; ce qui l'empêche, une phrase qu'il peut corriger.

mod chercher;
mod dater;
mod decrit;
mod disposer;
mod domaines;
mod grouper;
mod lire;
mod neuf;
mod partir;
mod repondre;
mod temps;
mod verifier;

use super::json::Json;
use crate::app::GlucoseApp;
use crate::renderer::card::libre::largeur_libre;
use crate::renderer::card::text_card_fit_height;
use crate::renderer::richtext::TextMode;
use decrit::boite_en_json;
use glucose_core::geometry::Rect;
use glucose_core::store::agents::{Lien, Maison, Place, Refus};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, ArrowPredicate, BoardImage, DEFAULT_TEXT_CARD_WIDTH};

/// Les arguments d'un appel, lus par leur nom.
struct Args<'a>(&'a Json);

impl<'a> Args<'a> {
    fn texte(&self, cle: &str) -> Option<&'a str> {
        self.0.get(cle).and_then(Json::as_str)
    }

    fn requis(&self, cle: &str) -> Result<&'a str, String> {
        self.texte(cle)
            .ok_or_else(|| format!("l'argument « {cle} » manque, ou n'est pas un texte"))
    }

    fn nombre(&self, cle: &str) -> Option<f64> {
        self.0
            .get(cle)
            .and_then(Json::as_f64)
            .filter(|n| n.is_finite())
    }

    fn oui(&self, cle: &str) -> bool {
        self.0.get(cle).and_then(Json::as_bool).unwrap_or(false)
    }

    /// Une couleur `#rrggbb`, ou rien ; autre chose est refusé plutôt que deviné.
    fn couleur(&self) -> Result<Option<String>, String> {
        match self.texte("couleur") {
            None => Ok(None),
            Some(c)
                if c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|h| h.is_ascii_hexdigit()) =>
            {
                Ok(Some(c.to_string()))
            }
            Some(c) => Err(format!("« {c} » n'est pas une couleur #rrggbb")),
        }
    }
}

impl GlucoseApp {
    /// **Exécute un outil** pour un agent, et rend ce qu'il dit à l'agent.
    pub(crate) fn executer_pour_un_agent(
        &mut self,
        nom: &str,
        arguments: &Json,
    ) -> Result<Json, String> {
        let a = Args(arguments);
        let board = a.texte("tableau").map_or_else(
            || self.store.project.active_board_id.clone(),
            str::to_string,
        );
        let issue = match nom {
            "glucose_lire" => self.agent_lire(&board, &a),
            "glucose_renommer" => self.agent_renommer(&board, &a),
            "glucose_ranger" => self.agent_ranger(&board, &a),
            "glucose_poser_texte" => self.agent_poser_texte(&board, &a),
            "glucose_poser_membrane" => self.agent_poser_membrane(&board, &a),
            "glucose_ecrire" => self.agent_ecrire(&board, &a),
            "glucose_relier" => self.agent_relier(&board, &a),
            "glucose_repondre" => self.agent_repondre(&board, &a),
            "glucose_poser_page" => self.agent_poser_page(&board, &a),
            "glucose_deplacer" => self.agent_deplacer(&board, &a),
            "glucose_retirer" => self.agent_retirer(&board, &a),
            "glucose_ouvrir_tableau" => self.agent_ouvrir_tableau(&a),
            "glucose_poser_domaine" => self.agent_poser_domaine(&board, &a),
            "glucose_domaines" => self.agent_lire_les_domaines(&a),
            "glucose_chercher" => self.agent_chercher(&a),
            "glucose_disposer" => self.agent_disposer(&board, &a),
            "glucose_grouper" => self.agent_grouper(&board, &a),
            "glucose_histoire" => self.agent_histoire(&a),
            "glucose_quoi_de_neuf" => self.agent_quoi_de_neuf(&a),
            "glucose_noter" => self.agent_noter(&a),
            "glucose_dater" => self.agent_dater(&board, &a),
            "glucose_verifier" => self.agent_verifier(&board),
            _ => Err(format!("Glucose n'a pas d'outil « {nom} »")),
        };
        // Ce qu'un agent pose apparaît à l'image suivante, sans attendre un geste de la main.
        self.mark_dirty();
        issue
    }

    /// **Ce que l'utilisateur désigne** : les nœuds qu'il a sélectionnés sur le tableau qu'il
    /// regarde — quand il écrit « ça » à l'agent, c'est cela. Rien sur un autre tableau : sa
    /// sélection n'y est pas. L'agent la lit, il n'y touche jamais (AGENT-2).
    fn ce_qu_il_designe(&self, board: &str) -> Json {
        if board != self.store.project.active_board_id {
            return Json::Liste(Vec::new());
        }
        let s = &self.store;
        Json::Liste(
            s.selected_image_ids
                .iter()
                .chain(&s.selected_annotation_ids)
                .map(|id| Json::from(id.as_str()))
                .collect(),
        )
    }

    /// La partie du canevas que l'écran montre, en unités du monde.
    fn ce_qu_il_voit(&self) -> Rect {
        let vp = self.store.viewport();
        let (l, t) = crate::canvas::screen_to_world(0.0, 0.0, &vp);
        let (w, h) = self.taille_de_la_fenetre();
        let (w, h) = (f64::from(w), f64::from(h));
        let (r, b) = crate::canvas::screen_to_world(w, h, &vp);
        Rect::new(l, t, r - l, b - t)
    }

    /// Un identifiant donné par l'agent, ou un neuf.
    fn id_d_agent(&mut self, a: &Args<'_>, prefixe: &str) -> String {
        a.texte("id")
            .map_or_else(|| self.store.generate_id(prefixe), str::to_string)
    }

    /// La boîte d'un nœud qui existe déjà — pour qu'une mise à jour sans position le laisse où
    /// il est.
    fn boite_existante(&self, board: &str, id: &str) -> Option<Rect> {
        self.store
            .project
            .annotation(board, id)
            .map(Annotation::bounds)
    }

    fn agent_poser_texte(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let texte = a.requis("texte")?;
        let couleur = a.couleur()?;
        let voulus = self.domaines_voulus(a)?;
        let id = self.id_d_agent(a, "text");
        let avant = self.boite_existante(board, &id);
        let largeur = a
            .nombre("largeur")
            .or(avant.map(|b| b.width))
            .unwrap_or(DEFAULT_TEXT_CARD_WIDTH);
        let operateur = partir::operateur_dit(a.texte("operateur"))?;
        // Un opérateur est un post-it : le dire suffit.
        let post_it = a.oui("post_it") || operateur.is_some_and(|o| o.is_some());
        let hauteur = text_card_fit_height(
            &self.renderer.typography,
            &self.renderer.math,
            texte,
            largeur,
        );
        let (dans, demandee) = (a.texte("dans"), demandee(a));
        let (boite, libre) = self
            .store
            .geste_d_agent(|s| {
                let taille = (largeur, hauteur);
                let p = placer(s, board, (demandee, avant), taille, dans, &[&id])?;
                let (x, y) = (p.x, p.y);
                let boite = Rect::new(x, y, largeur, hauteur);
                if let Some(m) = dans {
                    s.agrandir_la_membrane_pour(board, m, boite)?;
                }
                let neuf = if post_it {
                    Annotation::sticky(&id, x, y, texte)
                } else {
                    Annotation::text(&id, x, y, texte)
                };
                let ann = partir::un_texte(s, board, neuf, boite);
                s.poser_pour_un_agent(board, ann, dans)?;
                // La couleur par la loi du noyau, celle de la barre de l'humain (COULEUR-2).
                if let Some(c) = couleur.as_deref() {
                    s.colorer(board, std::slice::from_ref(&id), Some(c));
                }
                domaines::poser_les_domaines(s, board, &[&id], &voulus)?;
                let boite = partir::l_operateur(s, board, &id, operateur)?;
                Ok((boite, p.libre))
            })
            .map_err(|r| r.to_string())?;
        Ok(posee(&id, boite, libre))
    }

    fn agent_poser_membrane(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let couleur = a.couleur()?;
        let voulus = self.domaines_voulus(a)?;
        let id = self.id_d_agent(a, "membrane");
        let avant = self.boite_existante(board, &id);
        let (defaut_l, defaut_h) = crate::interactions::tools::NEW_CONTAINER_SIZE;
        let largeur = a
            .nombre("largeur")
            .or(avant.map(|b| b.width))
            .unwrap_or(defaut_l);
        let hauteur = a
            .nombre("hauteur")
            .or(avant.map(|b| b.height))
            .unwrap_or(defaut_h);
        let titre = a.texte("titre").map(str::to_string);
        let (dans, demandee) = (a.texte("dans"), demandee(a));
        let (boite, libre) = self
            .store
            .geste_d_agent(|s| {
                // Une membrane qui existe se déplace comme la main la déplace : ce qu'elle porte
                // la suit (DEPLACER-1) — son cadre déplacé seul laissait son contenu dehors.
                let p = match (demandee, avant) {
                    (Some(xy), Some(_)) => s.deplacer_pour_un_agent(board, &id, xy)?,
                    _ => placer(
                        s,
                        board,
                        (demandee, avant),
                        (largeur, hauteur),
                        dans,
                        &[&id],
                    )?,
                };
                // Puis son cadre, jamais plus serré que son contenu (fiche 185 § 4) ; et s'il
                // grandit sur un voisin, l'IA le sait.
                let boite = s.cadre_tenu(board, &id, Rect::new(p.x, p.y, largeur, hauteur))?;
                let maison = dans.map_or(Maison::OuIlTombe, Maison::Dite);
                let ici = s.place_libre(board, boite, maison, &[&id])?;
                let libre = p.libre && (ici.x, ici.y) == (boite.left, boite.top);
                if let Some(m) = dans {
                    s.agrandir_la_membrane_pour(board, m, boite)?;
                }
                let dit = (titre.as_deref(), couleur.as_deref());
                let ann = partir::une_membrane(s, board, &id, boite, dit);
                s.poser_pour_un_agent(board, ann, dans)?;
                domaines::poser_les_domaines(s, board, &[&id], &voulus)?;
                Ok((boite, libre))
            })
            .map_err(|r| r.to_string())?;
        Ok(posee(&id, boite, libre))
    }

    fn agent_ecrire(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let (id, texte) = (a.requis("id")?, a.requis("texte")?);
        let ajouter = a.oui("ajouter");
        let r = &self.renderer;
        let mesure = (&r.typography, &r.math, &r.mises_en_page);
        self.store
            .geste_d_agent(|s| {
                s.ecrire_pour_un_agent(board, id, texte, ajouter)?;
                // Une carte de texte se tient à la taille de son contenu (TEXT-FIT-1) ; un texte
                // libre, à la largeur de sa plus longue ligne (TEXT-FIT-3, fiche 198).
                let tenu = s.project.annotation(board, id).and_then(|n| match n {
                    Annotation::Text { text, libre, .. } => {
                        Some((text.clone(), *libre, n.bounds().width))
                    }
                    _ => None,
                });
                if let Some((texte, libre, largeur)) = tenu {
                    let largeur = match libre {
                        true => largeur_libre(mesure, &texte, TextMode::Rendered),
                        false => largeur,
                    };
                    let hauteur = text_card_fit_height(mesure.0, mesure.1, &texte, largeur);
                    s.tenir_la_taille_pour_un_agent(board, id, (largeur, hauteur))?;
                }
                Ok(())
            })
            .map_err(|r| r.to_string())?;
        let boite = self.boite_existante(board, id).unwrap_or(Rect::ZERO);
        Ok(pose(id, boite))
    }

    fn agent_relier(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let relation = match a.texte("relation") {
            None => None,
            Some(r) => Some(
                ArrowPredicate::ALL
                    .into_iter()
                    .find(|p| p.as_str() == r)
                    .ok_or_else(|| format!("« {r} » n'est pas une relation de Glucose"))?,
            ),
        };
        let id = self.id_d_agent(a, "arrow");
        let lien = Lien {
            id: &id,
            source: a.requis("source")?,
            cible: a.requis("cible")?,
            passage_source: a.texte("passage_source"),
            passage_cible: a.texte("passage_cible"),
            relation,
            texte: a.texte("texte"),
        };
        let id = self
            .store
            .geste_d_agent(|s| s.relier_pour_un_agent(board, lien))
            .map_err(|r| r.to_string())?;
        Ok(Json::objet([("id", Json::from(id))]))
    }

    fn agent_deplacer(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let id = a.requis("id")?;
        let (Some(x), Some(y)) = (a.nombre("x"), a.nombre("y")) else {
            return Err("les arguments « x » et « y » sont des nombres".to_string());
        };
        let place = self
            .store
            .geste_d_agent(|s| s.deplacer_pour_un_agent(board, id, (x, y)))
            .map_err(|r| r.to_string())?;
        let ou = Json::objet([("x", Json::Nombre(place.x)), ("y", Json::Nombre(place.y))]);
        let dit = Json::objet([("id", Json::from(id)), ("place", ou)]);
        Ok(attention(dit, place.libre))
    }

    fn agent_retirer(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let ids: Vec<&str> =
            a.0.get("ids")
                .and_then(Json::as_liste)
                .ok_or("l'argument « ids » est une liste d'identifiants")?
                .iter()
                .filter_map(Json::as_str)
                .collect();
        let n = self
            .store
            .geste_d_agent(|s| s.retirer_pour_un_agent(board, &ids))
            .map_err(|r| r.to_string())?;
        Ok(Json::objet([("retires", Json::Nombre(n as f64))]))
    }

    /// Un onglet à l'agent, par son nom : le même nom, le même onglet.
    fn agent_ouvrir_tableau(&mut self, a: &Args<'_>) -> Result<Json, String> {
        let nom = a.requis("nom")?.trim();
        if nom.is_empty() {
            return Err("un onglet a un nom".into());
        }
        let (id, cree) = self
            .store
            .ouvrir_un_tableau_pour_un_agent(nom)
            .map_err(|r| r.to_string())?;
        Ok(Json::objet([
            ("tableau", Json::from(id.as_str())),
            ("nom", Json::from(nom)),
            ("cree", Json::Bool(cree)),
        ]))
    }

    /// **Une page web** : sa capture, qui garde son adresse — le double-clic l'ouvre
    /// (`interactions::pick`) —, et sous elle un texte qui dit son titre et son adresse, où
    /// l'agent écrira ce qu'il y a lu.
    fn agent_poser_page(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let adresse = a.requis("adresse")?;
        if !crate::interactions::links::adresse_web(adresse) {
            return Err(format!(
                "« {adresse} » n'est pas une adresse http:// ou https://"
            ));
        }
        let capture = match a.texte("capture") {
            Some(chemin) => Some(self.lire_une_capture(chemin)?),
            None => None,
        };
        let voulus = self.domaines_voulus(a)?;
        let id = self.id_d_agent(a, "page");
        let legende = format!("{id}-texte");
        let largeur = a.nombre("largeur").unwrap_or(DEFAULT_TEXT_CARD_WIDTH);
        let texte = legende_d_une_page(a.texte("titre"), adresse, a.texte("texte"));
        let hauteur_texte = text_card_fit_height(
            &self.renderer.typography,
            &self.renderer.math,
            &texte,
            largeur,
        );
        let hauteur_photo = capture
            .as_ref()
            .map_or(0.0, |(_, (w, h))| largeur * h / w.max(1.0));
        let (dans, demandee) = (a.texte("dans"), demandee(a));
        let avant = self.boite_d_une_page(board, &id);
        let (boite, libre) = self
            .store
            .geste_d_agent(|s| {
                let ecart = if capture.is_some() {
                    glucose_core::store::zones::MARGE
                } else {
                    0.0
                };
                let taille = (largeur, hauteur_photo + ecart + hauteur_texte);
                let p = placer(s, board, (demandee, avant), taille, dans, &[&id, &legende])?;
                let (x, y) = (p.x, p.y);
                let boite = Rect::new(x, y, taille.0, taille.1);
                if let Some(m) = dans {
                    s.agrandir_la_membrane_pour(board, m, boite)?;
                }
                if let Some((cle, (w, h))) = &capture {
                    let mut img = BoardImage::new(
                        &id,
                        x + largeur / 2.0,
                        y + hauteur_photo / 2.0,
                        largeur,
                        hauteur_photo,
                    );
                    img.src = Some(cle.clone());
                    (img.original_width, img.original_height) = (*w, *h);
                    img.source_url = Some(adresse.to_string());
                    s.poser_une_photo_pour_un_agent(board, img, dans)?;
                }
                let mut ann = Annotation::text(&legende, x, y + hauteur_photo + ecart, texte);
                if let Annotation::Text { width, height, .. } = &mut ann {
                    (*width, *height) = (Some(largeur), Some(hauteur_texte));
                }
                s.poser_pour_un_agent(board, ann, dans)?;
                let photo = capture.is_some().then_some(id.as_str());
                let noeuds: Vec<&str> = photo.into_iter().chain([legende.as_str()]).collect();
                domaines::poser_les_domaines(s, board, &noeuds, &voulus)?;
                Ok((boite, p.libre))
            })
            .map_err(|r| r.to_string())?;
        let photo = capture.is_some().then(|| id.clone());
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

    /// **Les octets d'une capture, confiés au document** : ils s'y scellent comme ceux d'une
    /// image qu'une page livre (DEPOT-4) — le fichier de l'agent peut disparaître ensuite.
    fn lire_une_capture(&mut self, chemin: &str) -> Result<(String, (f64, f64)), String> {
        // Une IA du nuage ne lit pas les fichiers de cet ordinateur (C1, fiche 116).
        if !self.lancement.agents.portee.machine {
            return Err(
                "« capture » lit un fichier de cet ordinateur : une IA du nuage ne le \
                        peut pas — pose la page sans capture"
                    .into(),
            );
        }
        let octets = std::fs::read(chemin)
            .map_err(|e| format!("la capture « {chemin} » ne se lit pas : {e}"))?;
        let recu = crate::plateforme::moisson::Recu::nouveau("capture.png", octets)
            .ok_or_else(|| format!("la capture « {chemin} » est vide"))?;
        self.sceller_une_image(recu, 0)
            .map_err(|_| format!("« {chemin} » n'est pas une image que Glucose sait lire"))
    }
}

/// La position que l'agent demande, s'il en donne une.
fn demandee(a: &Args<'_>) -> Option<(f64, f64)> {
    a.nombre("x").zip(a.nombre("y"))
}

/// **La place d'un nœud qu'un agent pose** (PLACE-1, fiche 185) : la position demandée — sans
/// elle, la place d'un nœud neuf (sous le contenu de `dans`, ou à droite du tableau) —, glissée à
/// la place libre la plus proche ([`Store::place_libre`]). Un nœud qui existe déjà et dont on ne
/// donne pas la position reste où il est : seul son contenu change.
fn placer(
    s: &Store,
    board: &str,
    (demandee, avant): (Option<(f64, f64)>, Option<Rect>),
    (l, h): (f64, f64),
    dans: Option<&str>,
    bougent: &[&str],
) -> Result<Place, Refus> {
    let (x, y) = match (demandee, avant) {
        (Some(p), _) => p,
        (None, Some(b)) => {
            return Ok(Place {
                x: b.left,
                y: b.top,
                libre: true,
            })
        }
        (None, None) => s.place_pour_un_agent(board, dans)?,
    };
    let maison = dans.map_or(Maison::OuIlTombe, Maison::Dite);
    s.place_libre(board, Rect::new(x, y, l, h), maison, bougent)
}

/// Ce qu'une page dit sous sa capture : son titre en gras, son adresse en lien (`Ctrl`+clic
/// l'ouvre), puis ce qu'on y a lu.
fn legende_d_une_page(titre: Option<&str>, adresse: &str, texte: Option<&str>) -> String {
    let domaine = adresse
        .split("://")
        .nth(1)
        .and_then(|reste| reste.split('/').next())
        .unwrap_or(adresse);
    let mut s = String::new();
    if let Some(t) = titre.filter(|t| !t.trim().is_empty()) {
        s.push_str(&format!("**{}**\n", t.trim()));
    }
    s.push_str(&format!("[{domaine}]({adresse})"));
    if let Some(t) = texte.filter(|t| !t.trim().is_empty()) {
        s.push_str("\n\n");
        s.push_str(t);
    }
    s
}

fn pose(id: &str, boite: Rect) -> Json {
    Json::objet([("id", Json::from(id)), ("boite", boite_en_json(boite))])
}

fn posee(id: &str, boite: Rect, libre: bool) -> Json {
    attention(pose(id, boite), libre)
}

/// **Aucune place libre près de là** (PLACE-1) : la plus proche a été prise quand même, et l'IA
/// le sait — un chevauchement qu'elle ignorerait, l'humain le verrait seul.
fn attention(mut dit: Json, libre: bool) -> Json {
    if let (false, Json::Objet(champs)) = (libre, &mut dit) {
        champs.push((
            "attention".to_string(),
            Json::from(
                "aucune place libre près de là : posé au plus près, il chevauche ou fait \
                 déborder une membrane — glucose_verifier dit quoi ; déplace-le ou range autour",
            ),
        ));
    }
    dit
}

#[cfg(test)]
mod tests;
