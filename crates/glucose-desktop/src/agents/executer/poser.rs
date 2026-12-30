//! **Poser, écrire, relier, déplacer, retirer** : les gestes d'un agent sur les nœuds d'un tableau.
//!
//! Chacun lit ses arguments, mesure ce que le noyau ne sait pas mesurer, et confie l'écriture au
//! noyau en **un** geste (AGENT-1, AGENT-2).

use super::decrit::coordonnee;
use super::etabli::{demandee, placer, Etabli};
use super::table::cites;
use super::{attention, domaines, partir, pose, posee, Args};
use crate::agents::json::Json;
use crate::agents::lecture::empreinte;
use crate::renderer::card::libre::largeur_libre;
use crate::renderer::richtext::TextMode;
use glucose_core::geometry::Rect;
use glucose_core::store::agents::{Deplacement, Lien, Maison, Refus};
use glucose_core::store::journal::{Etiquette, Placeur};
use glucose_core::store::pousser::plafond_de_page;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, ArrowPredicate};
use std::collections::{BTreeMap, HashSet};

/// **Un nœud qui existait a pu grandir** : ses voisins s'écartent, puis la membrane nommée le tient. Un neuf a cherché sa place.
fn tenir_sa_place(
    s: &mut Store,
    board: &str,
    (id, avant): (&str, Option<Rect>),
    dans: Option<&str>,
) -> Result<(), Refus> {
    let Some(b) = avant else { return Ok(()) };
    s.ecarter_ce_qu_il_recouvre(board, id, (b.width, b.height));
    match dans {
        Some(m) => s.agrandir_la_membrane_pour(board, m, s.boite_d_un_noeud(board, id)?),
        None => Ok(()),
    }
}

impl Etabli<'_> {
    pub(super) fn agent_poser_texte(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let couleur = a.couleur()?;
        let voulus = self.domaines_voulus(a)?;
        let la = a
            .texte("id")
            .and_then(|id| partir::ce_qu_il_dit(self.store, board, id));
        // Seul ce que l'appel nomme change : le texte d'un nœud qui existe n'a pas à se redire (fiche 593).
        let texte = match (a.texte("texte"), &la) {
            (Some(t), _) => t,
            (None, Some((la, _))) => la.as_str(),
            (None, None) => a.requis("texte")?,
        };
        let id = self.id_d_agent(a, "text");
        let avant = self.boite_existante(board, &id);
        let largeur = match a.taille("largeur")?.or(avant.map(|b| b.width)) {
            Some(l) => l,
            None => self.largeur_lisible(texte)?,
        };
        let operateur = partir::operateur_dit(a.texte("operateur"))?;
        // Un opérateur est un post-it : le dire suffit.
        let dit = a.0.get("post_it").and_then(Json::as_bool);
        let en_est_un = la.as_ref().is_some_and(|(_, post_it)| *post_it);
        let post_it = dit.unwrap_or(en_est_un) || operateur.is_some_and(|o| o.is_some());
        // Récrire un texte qui défilait dans sa page ne le déplie pas.
        let (entier, page) = (
            self.mesurer(texte, largeur),
            self.page_qui_defile(board, &id),
        );
        let (entier, page) = (entier?, page?);
        let hauteur = page.map_or(entier, |p| entier.min(plafond_de_page(p)));
        let (dans, demandee) = (self.maison(a, avant.is_none()), demandee(a)?);
        let (boite, libre) = self
            .store
            .geste_d_agent(|s| {
                let taille = (largeur, hauteur);
                let p = placer(s, board, (demandee, avant), taille, (dans, false), &[&id])?;
                let (x, y) = (p.x, p.y);
                let boite = Rect::new(x, y, largeur, hauteur);
                if let Some(m) = dans.filter(|_| avant.is_none()) {
                    s.agrandir_la_membrane_pour(board, m, boite)?;
                }
                let neuf = if post_it {
                    Annotation::sticky(&id, x, y, texte)
                } else {
                    Annotation::text(&id, x, y, texte)
                };
                let ann = partir::un_texte(s, board, neuf, boite);
                s.poser_pour_un_agent(board, ann, dans)?;
                tenir_sa_place(s, board, (&id, avant), dans)?;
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

    pub(super) fn agent_poser_membrane(
        &mut self,
        board: &str,
        a: &Args<'_>,
    ) -> Result<Json, String> {
        let couleur = a.couleur()?;
        let voulus = self.domaines_voulus(a)?;
        let id = self.id_d_agent(a, "membrane");
        let avant = self.boite_existante(board, &id);
        let (defaut_l, defaut_h) = crate::interactions::tools::NEW_CONTAINER_SIZE;
        let largeur = a
            .taille("largeur")?
            .or(avant.map(|b| b.width))
            .unwrap_or(defaut_l);
        let hauteur = a
            .taille("hauteur")?
            .or(avant.map(|b| b.height))
            .unwrap_or(defaut_h);
        let titre = a.texte("titre").map(str::to_string);
        let mode = partir::mode_dit(a.texte("mode"))?;
        let titree = glucose_core::membrane_titre::porte_un_titre(titre.as_deref());
        let (dans, demandee) = (self.maison(a, avant.is_none()), demandee(a)?);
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
                        (dans, titree),
                        &[&id],
                    )?,
                };
                // Puis son cadre, jamais plus serré que son contenu (fiche 185 § 4), sans redresser ce qui
                // en débordait déjà (🐞 375) ; et s'il grandit sur un voisin qui ne s'écarte pas, l'IA
                // le sait.
                let voulue = Rect::new(p.x, p.y, largeur, hauteur);
                let boite = s.cadre_tenu_sur_place(board, &id, voulue)?;
                if let Some(m) = dans.filter(|_| avant.is_none()) {
                    s.agrandir_la_membrane_pour(board, m, boite)?;
                }
                let dit = (titre.as_deref(), couleur.as_deref());
                let ann = partir::une_membrane(s, board, &id, boite, dit);
                s.poser_pour_un_agent(board, ann, dans)?;
                tenir_sa_place(s, board, (&id, avant), dans)?;
                let maison = dans.map_or(Maison::OuIlTombe, Maison::Dite);
                let vue = glucose_core::membrane_titre::vue(boite, titree);
                let ici = s.place_libre(board, vue, maison, &[&id])?;
                let libre = p.libre && (ici.x, ici.y) == (vue.left, vue.top);
                partir::le_mode(s, board, &id, mode);
                domaines::poser_les_domaines(s, board, &[&id], &voulus)?;
                // Née dans une minimisée, sa place est celle du dedans : la vraie se relit.
                Ok((s.boite_d_un_noeud(board, &id)?, libre))
            })
            .map_err(|r| r.to_string())?;
        Ok(posee(&id, boite, libre))
    }

    pub(super) fn agent_ecrire(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let (id, texte) = (a.requis("id")?, a.requis("texte")?);
        let (ajouter, passage) = (a.oui("ajouter"), a.texte("passage"));
        // Tenu pour absent, il ferait de « texte » le nœud entier : une ligne à la place d'une page.
        let dit = a.0.get("passage");
        if passage.is_none() && dit.is_some_and(|p| !matches!(p, Json::Nul)) {
            return Err("« passage » est un texte : les mots exacts à remplacer".into());
        }
        if ajouter && passage.is_some() {
            return Err("« passage » remplace, « ajouter » allonge : l'un ou l'autre".into());
        }
        let mesure = self.polices;
        let page = self.page_qui_defile(board, id)?;
        self.store
            .geste_d_agent(|s| {
                match passage {
                    Some(passage) => s.remplacer_pour_un_agent(board, id, passage, texte)?,
                    None => s.ecrire_pour_un_agent(board, id, texte, ajouter)?,
                }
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
                    let hauteur_a = |l: f64| {
                        let entier =
                            (mesure.2.hauteur((mesure.0, mesure.1), &texte, l)).unwrap_or(l);
                        page.map_or(entier, |p| entier.min(plafond_de_page(p)))
                    };
                    s.tenir_la_taille_pour_un_agent(board, id, largeur, &hauteur_a)?;
                    // Un fil doit encore le mesurer (🐞 481) : ce refus défait le geste, qui se rejouera.
                    if mesure.2.il_en_manque() {
                        return Err(Refus::GesteEnCours);
                    }
                }
                Ok(())
            })
            .map_err(|r| r.to_string())?;
        let boite = self.boite_existante(board, id).unwrap_or(Rect::ZERO);
        let mut dit = pose(id, boite);
        let noeud = self.store.project.annotation(board, id);
        // De quoi savoir, à la prochaine lecture, si un autre y a écrit depuis : jamais le texte, qu'il connaît.
        if let (Json::Objet(champs), Some(texte)) = (&mut dit, noeud.and_then(Annotation::own_text))
        {
            champs.push(("empreinte".to_string(), Json::from(empreinte(&texte))));
        }
        Ok(dit)
    }

    pub(super) fn agent_relier(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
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

    /// **Déplacer, un nœud ou plusieurs** (DEPLACER-2, fiche 593) : un seul geste, donc un seul `Ctrl+Z`. La réponse dit où
    /// chacun a fini, et dans quelle membrane.
    pub(super) fn agent_deplacer(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let plusieurs = a.0.get("noeuds").map(|l| {
            l.as_liste().filter(|l| !l.is_empty()).ok_or(
                "l'argument « noeuds » est une liste de déplacements : id, puis x et y, ou dans",
            )
        });
        let plusieurs = plusieurs.transpose()?;
        let voulus = match plusieurs {
            // Chacun dit ce qu'il doit mesurer avant qu'un seul arrête l'appel (🐞 481).
            Some(l) => (l.iter().map(|n| self.deplacement(board, &Args(n))))
                .collect::<Vec<_>>()
                .into_iter()
                .collect::<Result<Vec<_>, _>>()?,
            None => vec![self.deplacement(board, a)?],
        };
        let arrivees = self
            .store
            .geste_d_agent(|s| {
                let arrivees = s.deplacer_tout_pour_un_agent(board, &voulus)?;
                s.end_live_edit_etiquete(Etiquette::Place(Placeur::Deplacer));
                Ok(arrivees)
            })
            .map_err(|r| r.to_string())?;
        let mut dits: Vec<Json> = (voulus.iter().zip(&arrivees))
            .map(|(v, a)| {
                let ou = [("x", coordonnee(a.place.x)), ("y", coordonnee(a.place.y))];
                let membrane = a.membrane.as_deref().map_or(Json::Nul, Json::from);
                let dit = Json::objet([
                    ("id", Json::from(v.id)),
                    ("place", Json::objet(ou)),
                    ("membrane", membrane),
                ]);
                attention(dit, a.place.libre)
            })
            .collect();
        Ok(match plusieurs {
            None => dits.remove(0),
            Some(_) => Json::objet([("noeuds", Json::Liste(dits))]),
        })
    }

    /// Un déplacement, tel que l'appel le dit. La hauteur d'un texte est celle de ce qu'il dit, à sa largeur.
    fn deplacement<'a>(&self, board: &str, a: &Args<'a>) -> Result<Deplacement<'a>, String> {
        let (x, y) = (a.coordonnee("x")?, a.coordonnee("y")?);
        if x.is_some() != y.is_some() {
            return Err("« x » et « y » vont ensemble".to_string());
        }
        let id = a.requis("id")?;
        let (largeur, hauteur) = (a.taille("largeur")?, a.taille("hauteur")?);
        let la = self.boite_existante(board, id).unwrap_or(Rect::ZERO);
        let l = largeur.unwrap_or(la.width);
        let taille = match partir::ce_qu_il_dit(self.store, board, id) {
            _ if largeur.or(hauteur).is_none() => None,
            Some((texte, _)) => Some((l, self.mesurer(&texte, l)?)),
            None => Some((l, hauteur.unwrap_or(la.height))),
        };
        Ok(Deplacement {
            id,
            ou: x.zip(y),
            dans: a.texte("dans"),
            taille,
        })
    }

    pub(super) fn agent_retirer(&mut self, board: &str, a: &Args<'_>) -> Result<Json, String> {
        let ids: Vec<&str> =
            a.0.get("ids")
                .and_then(Json::as_liste)
                .ok_or("l'argument « ids » est une liste d'identifiants")?
                .iter()
                .filter_map(Json::as_str)
                .collect();
        let fait = self
            .store
            .geste_d_agent(|s| s.retirer_pour_un_agent(board, &ids))
            .map_err(|r| r.to_string())?;
        let mut dit = vec![("retires", Json::Nombre(fait.retires as f64))];
        if fait.avec_les_dossiers > 0 {
            let n = fait.avec_les_dossiers as f64;
            dit.push(("avec_les_dossiers", Json::Nombre(n)));
        }
        let partis = ids
            .iter()
            .copied()
            .filter(|id| !fait.introuvables.iter().any(|i| i == id));
        let encore = self.encore_cites(&partis.collect());
        if !encore.is_empty() {
            dit.push(("encore_cites", Json::Liste(encore)));
        }
        if !fait.introuvables.is_empty() {
            let noms = fait.introuvables.into_iter().map(Json::from).collect();
            dit.push(("introuvables", Json::Liste(noms)));
        }
        Ok(Json::objet(dit))
    }

    /// **Les nœuds retirés que des textes nomment encore**, et lesquels : chacune de ces phrases ne mène plus nulle part.
    fn encore_cites(&self, partis: &HashSet<&str>) -> Vec<Json> {
        let mut par: BTreeMap<(&str, &str), Vec<Json>> = BTreeMap::new();
        for b in &self.store.project.boards {
            for a in &b.annotations {
                let texte = a.own_text().unwrap_or_default();
                for cite in cites(&texte, a.id(), partis) {
                    let nom = partis.get(cite).copied().unwrap_or_default();
                    let la = par.entry((nom, b.id.as_str())).or_default();
                    la.push(Json::from(a.id()));
                }
            }
        }
        let dire = |((id, tableau), par)| {
            Json::objet([
                ("id", Json::from(id)),
                ("tableau", Json::from(tableau)),
                ("par", Json::Liste(par)),
            ])
        };
        par.into_iter().map(dire).collect()
    }

    /// Un onglet à l'agent, par son nom : le même nom, le même onglet.
    pub(super) fn agent_ouvrir_tableau(&mut self, a: &Args<'_>) -> Result<Json, String> {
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
}
