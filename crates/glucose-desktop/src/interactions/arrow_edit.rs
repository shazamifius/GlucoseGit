//! Les coudes d'une flèche : les poser, les déplacer, les retirer (ARROW-3).
//!
//! Glucose Tauri donne à une flèche sélectionnée deux sortes de poignées
//! (`ArrowSvgLayer.tsx`) : un disque sur chaque **coude**, qu'on glisse et qu'un double-clic
//! retire, et un losange au **milieu de chaque tronçon**, dont l'appui insère un coude.
//!
//! # Poser et déplacer sont ici **un seul** geste
//!
//! Glucose Tauri insère le coude à l'appui, et il faut relâcher puis le reprendre pour le
//! bouger. Ici, l'appui sur un milieu insère le coude **et ouvre le glisser dessus** : on
//! tire le tronçon là où on le veut d'un seul mouvement.
//!
//! Ce n'est pas une divergence gratuite, c'est DRAW-1 appliqué à un coude : l'objet naît
//! sous la main, il suit la main, et le relâchement décide. **Il ne naît qu'une fois la main
//! partie** (fiche 654) : le milieu d'une flèche est aussi l'endroit où son texte se lit, et le
//! double-clic qui venait l'écrire la pliait. Aucun mode, aucun modificateur.
//!
//! # Une flèche qui contourne (FLECHE-5)
//!
//! Sans coude, une flèche passe par les étapes de son détour, que le rendu calcule. Ses
//! poignées sont celles de ce qu'on voit : un disque sur chaque étape, un losange au milieu de
//! chaque tronçon. Le premier geste qui **change** quelque chose fige l'itinéraire en coudes —
//! glisser une étape, en retirer une d'un double-clic, insérer un coude au milieu d'un
//! tronçon. Un simple clic sur une étape ne change rien : la flèche continue de contourner.

use crate::app::{GlucoseApp, LastClickInfo};

/// Le rang d'un clic dans une série rapprochée, **sans lire l'horloge**.
///
/// # Pourquoi cette fonction existe à part
///
/// La décision tenait en quatre lignes au milieu d'une méthode qui, elle, demandait l'heure.
/// Elle n'était donc vérifiable qu'à travers un test d'intégration visant une milliseconde de
/// marge — et entre l'instant que ce test posait et celui que le code lisait, il s'écoulait du
/// temps réel : un rendu, une machine chargée, un autre banc en parallèle. Le test échouait au
/// hasard sans rien dire de faux sur le code, ce qui est pire qu'un test absent.
///
/// Ici l'heure est une **donnée**, comme dans [`glucose_core::anim`] : les bornes se vérifient
/// exactement, et le test d'intégration n'a plus qu'à montrer que le câblage tient.
pub fn rang_du_clic(
    precedent: Option<&LastClickInfo>,
    cle: &str,
    (position, tremblement): ((f64, f64), f64),
    maintenant_ms: i64,
) -> u32 {
    let Some(last) = precedent else {
        return 1;
    };
    let ecoule = maintenant_ms - last.at_ms;
    let bouge = (last.pos.0 - position.0).hypot(last.pos.1 - position.1);
    if last.id == cle && ecoule < pick_consts::DBLCLICK_MS && bouge < tremblement {
        last.count + 1
    } else {
        1
    }
}
use glucose_core::arrow::{self, ArrowHandle, Extremite, HandleKind};
use glucose_core::hit_priority::pick_consts;

/// Un coude qui naîtra si la main part : l'itinéraire à figer d'abord, et d'où elle est partie.
#[derive(Debug, Clone)]
pub struct CoudeANaitre {
    depart: (f64, f64),
    detour: Vec<(f64, f64)>,
    milieu: (f64, f64),
}

/// Le coude qu'on tient sous la main.
#[derive(Debug, Clone)]
pub struct BendSession {
    /// La flèche à laquelle il appartient.
    pub arrow_id: String,
    /// Son rang parmi les coudes de cette flèche.
    pub bend: usize,
    /// L'itinéraire à figer en coudes au premier mouvement, si la flèche contournait sans
    /// coude (FLECHE-5) — vide sinon.
    pub a_figer: Vec<(f64, f64)>,
    /// Le milieu d'un tronçon est pressé, et son coude pas encore né.
    pub a_naitre: Option<CoudeANaitre>,
    /// Le bout qu'on tient, quand ce n'est pas un coude (BOUT-1).
    pub bout: Option<Extremite>,
    /// Le nœud auquel ce bout tenait quand on l'a pris.
    pub tenait: Option<String>,
}

/// Une poignée de flèche trouvée sous la main, et les étapes du détour qu'elle porte si la
/// flèche contourne sans coude.
type PoigneeTrouvee = (String, ArrowHandle, Vec<(f64, f64)>);

impl GlucoseApp {
    /// Le rang de ce clic sur une cible **qui n'est pas un nœud**, comme une poignée.
    ///
    /// Le comptage des clics rapprochés sert déjà à ouvrir un nœud ([`super::pick`]) ; une
    /// poignée de coude n'en est pas un, mais la question posée est exactement la même —
    /// « ce clic suit-il le précédent, au même endroit ? ». La clé est donc une chaîne
    /// libre, et le compte se partage : deux horloges pour une question, c'est une
    /// divergence qui attend son bug.
    pub(crate) fn click_count_at(&self, cle: &str) -> u32 {
        rang_du_clic(
            self.last_click.as_ref(),
            cle,
            (self.mouse_pos, self.tremblement()),
            self.now_ms(),
        )
    }

    /// Retient ce clic et son rang, pour que le suivant puisse se compter.
    pub(crate) fn remember_click(&mut self, cle: String, count: u32) {
        self.last_click = Some(LastClickInfo {
            at_ms: self.now_ms(),
            pos: self.mouse_pos,
            id: cle,
            count,
        });
    }

    /// La poignée de flèche sous ce point du monde, s'il y en a une.
    ///
    /// Seules les flèches **sélectionnées** en ont : une poignée est une affordance de ce
    /// qu'on manipule, et les faire toutes apparaître couvrirait le canevas de disques.
    fn arrow_handle_at(&self, wx: f64, wy: f64) -> Option<PoigneeTrouvee> {
        let board = self.store.active_board()?;
        let scale = self.zoom_logique();
        // Les poignées se cherchent sur le tracé que le dessin pose (FLECHE-4).
        let noeuds = crate::renderer::arrow::NoeudsDuRendu {
            vues: &[],
            board,
            index: Some(&self.renderer.spatial_hash),
            typographie: &self.renderer.typography,
            math: &self.renderer.math,
            contournement: Some(self.renderer.contournement()),
        };
        self.store.selected_arrows().into_iter().find_map(|ann| {
            let handle = arrow::handle_at(ann, noeuds, (wx, wy), scale)?;
            Some((ann.id().to_string(), handle, detour(ann, noeuds)))
        })
    }

    /// L'appui a-t-il attrapé une poignée de flèche ? Si oui, le geste commence.
    ///
    /// Rend `true` quand le clic a été consommé — l'appelant ne doit alors ni sélectionner
    /// ni commencer un glisser de nœud.
    pub fn begin_arrow_bend(&mut self, wx: f64, wy: f64) -> bool {
        // `Ctrl` retire la flèche de la sélection, même au milieu, où est son losange.
        if self.modifiers.control_key() {
            return false;
        }
        let Some((arrow_id, handle, detour)) = self.arrow_handle_at(wx, wy) else {
            return false;
        };
        let board = self.store.project.active_board_id.clone();

        // **Tout** clic sur une poignée se retient, milieu compris : le rang d'un clic se
        // compte contre le précédent, et un clic oublié laisserait le suivant se comparer à
        // un clic bien plus ancien, sur tout autre chose.
        let cle = match handle.kind {
            HandleKind::Bend(index) => format!("bend:{arrow_id}:{index}"),
            // Le milieu est la flèche elle-même : le clic qui l'a choisie compte déjà.
            HandleKind::Midpoint(_) => arrow_id.clone(),
            HandleKind::Extremite(bout) => format!("bout:{arrow_id}:{bout:?}"),
        };
        let rang = self.click_count_at(&cle);
        self.remember_click(cle, rang);
        // Un double-clic au milieu écrit sur la flèche, comme partout ailleurs le long d'elle.
        if rang > 1 && matches!(handle.kind, HandleKind::Midpoint(_)) {
            let texte = self.editable_text_of(&arrow_id).unwrap_or_default();
            self.start_text_edit(arrow_id, texte);
            self.sonder();
            return true;
        }
        let mut a_naitre = None;

        // Tout le geste — le figement éventuel, l'insertion ou le retrait, le glisser qui suit
        // — tient dans une seule entrée d'annulation.
        self.store.begin_live_edit();
        let (bend, a_figer, bout) = match handle.kind {
            // Un double-clic sur un coude le retire : une flèche qu'on a trop pliée se déplie
            // du même geste qui l'a pliée, et au même endroit.
            HandleKind::Bend(index) if rang > 1 => {
                self.store.figer_arrow_route(&board, &arrow_id, &detour);
                self.store.remove_arrow_bend(&board, &arrow_id, index);
                self.store.end_live_edit();
                self.sonder();
                return true;
            }
            // Une étape de détour ne se fige qu'au premier mouvement.
            HandleKind::Bend(index) => (index, detour, None),
            HandleKind::Midpoint(segment) => {
                a_naitre = Some(CoudeANaitre {
                    depart: (wx, wy),
                    detour,
                    milieu: handle.at,
                });
                (segment, Vec::new(), None)
            }
            // Un bout ne change rien tant qu'il ne bouge pas : un clic le laisse où il est.
            HandleKind::Extremite(bout) => (0, Vec::new(), Some(bout)),
        };
        let tenait = bout.and_then(|b| self.noeud_du_bout(&arrow_id, b));
        self.bend_session = Some(BendSession {
            arrow_id,
            bend,
            a_figer,
            a_naitre,
            bout,
            tenait,
        });
        self.sonder();
        true
    }

    /// Le glisser en cours amène le coude sous le curseur.
    pub fn update_bend(&mut self, wx: f64, wy: f64) {
        // Le tremblement d'un double-clic ne plie rien : la même tolérance que lui.
        let tolerance = super::pick::DOUBLE_CLICK_SLOP_PX / self.zoom_logique();
        let Some(session) = self.bend_session.as_mut() else {
            return;
        };
        let part = |c: &CoudeANaitre| (wx - c.depart.0).hypot(wy - c.depart.1) > tolerance;
        if session.a_naitre.as_ref().is_some_and(|c| !part(c)) {
            return;
        }
        let a_naitre = session.a_naitre.take();
        let a_figer = std::mem::take(&mut session.a_figer);
        let session = session.clone();
        let board = self.store.project.active_board_id.clone();
        if let Some(bout) = session.bout {
            self.suivre_le_bout(&session.arrow_id, bout, (wx, wy));
            return;
        }
        if let Some(c) = a_naitre {
            self.store
                .figer_arrow_route(&board, &session.arrow_id, &c.detour);
            self.store
                .insert_arrow_bend(&board, &session.arrow_id, session.bend, c.milieu);
        }
        self.store
            .figer_arrow_route(&board, &session.arrow_id, &a_figer);
        self.store
            .move_arrow_bend(&board, &session.arrow_id, session.bend, (wx, wy));
        self.sonder();
    }

    /// **Le bout tenu suit la main** et s'accroche à ce qu'il approche, par la loi même qui
    /// accroche la pointe d'une flèche qu'on trace (ARROW-2, SNAP-3) — jamais à la flèche
    /// elle-même, ni au nœud de son autre bout (BOUT-1).
    fn suivre_le_bout(&mut self, fleche: &str, bout: Extremite, (wx, wy): (f64, f64)) {
        let board = self.store.project.active_board_id.clone();
        let autre = self.store.noeud_de_l_autre_bout(fleche, bout);
        let mut exclure = vec![fleche];
        exclure.extend(autre.as_deref());
        let cible = self.snap_for_arrow((wx, wy), &exclure);
        self.store
            .rebrancher_la_fleche(&board, fleche, bout, (cible.node.as_deref(), cible.point));
        self.sonder();
    }

    /// **Le coude sous la souris**, sur une flèche choisie : celui qu'un clic droit vise
    /// (COUDE-1).
    pub(crate) fn coude_sous_la_souris(&self) -> Option<crate::ui::CoudeVise> {
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let (fleche, poignee, a_figer) = self.arrow_handle_at(wx, wy)?;
        let HandleKind::Bend(rang) = poignee.kind else {
            return None;
        };
        Some(crate::ui::CoudeVise {
            fleche,
            rang,
            a_figer,
        })
    }

    /// **Retire le coude que le clic droit visait**, d'un seul geste annulable — celui du
    /// double-clic, que le menu nomme.
    pub(crate) fn retirer_le_coude_vise(&mut self) {
        let Some(coude) = self.ui.coude_vise.take() else {
            return;
        };
        let board = self.store.project.active_board_id.clone();
        self.store.begin_live_edit();
        self.store
            .figer_arrow_route(&board, &coude.fleche, &coude.a_figer);
        self.store
            .remove_arrow_bend(&board, &coude.fleche, coude.rang);
        self.store.end_live_edit();
        self.sonder();
    }

    /// **Redresse les flèches choisies**, d'un seul geste annulable : tous leurs coudes partent.
    pub(crate) fn redresser_les_fleches_choisies(&mut self) {
        let board = self.store.project.active_board_id.clone();
        let fleches: Vec<String> = self
            .store
            .selected_arrows()
            .iter()
            .map(|a| a.id().to_string())
            .collect();
        self.store.begin_live_edit();
        self.store.redresser_les_fleches(&board, &fleches);
        self.store.end_live_edit();
        self.sonder();
    }

    /// Le nœud auquel ce bout tient.
    fn noeud_du_bout(&self, fleche: &str, bout: Extremite) -> Option<String> {
        let autre = match bout {
            Extremite::Depart => Extremite::Arrivee,
            Extremite::Arrivee => Extremite::Depart,
        };
        self.store.noeud_de_l_autre_bout(fleche, autre)
    }

    /// Referme le geste du coude sur une seule entrée d'annulation. Un bout qui vient de rejoindre un autre nœud relie :
    /// il fait entrer celui du bord (🐞 359) ; un coude déplacé, un bout reposé où il était, ne rangent rien.
    pub fn finish_bend(&mut self) {
        let Some(session) = self.bend_session.take() else {
            return;
        };
        let tient = session
            .bout
            .and_then(|b| self.noeud_du_bout(&session.arrow_id, b));
        if tient != session.tenait {
            let board = self.store.project.active_board_id.clone();
            self.faire_entrer_par_la_fleche(&board, &session.arrow_id);
        }
        self.store.end_live_edit();
        self.sonder();
    }
}

/// **Les étapes du tracé d'une flèche** (FLECHE-5, COUDE-2) : les points intérieurs de son
/// tracé — ses coudes et les détours entre eux. Vide pour une flèche qui va droit.
fn detour(ann: &glucose_core::types::Annotation, noeuds: impl arrow::Noeuds) -> Vec<(f64, f64)> {
    let chemin = arrow::path_with(ann, noeuds).unwrap_or_default();
    if chemin.len() <= 2 {
        return Vec::new();
    }
    chemin[1..chemin.len() - 1].to_vec()
}

#[cfg(test)]
mod contour_membrane_tests;
#[cfg(test)]
mod contour_tests;
#[cfg(test)]
mod coude_2_tests;
#[cfg(test)]
mod mesures_tests;
#[cfg(test)]
mod tests;
