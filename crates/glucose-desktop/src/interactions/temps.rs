//! **La Time Machine**, du côté de l'application (HISTOIRE-3) : regarder un état passé,
//! revenir au présent, restaurer, poser un jalon.
//!
//! # Le passé se regarde à côté du présent
//!
//! Regarder le passé relit l'état du fichier dans un **second Store** (`Voyage::passe`), que
//! l'écran montre à la place du présent (`vu`). Le présent ne quitte jamais `self.store` : les
//! IA, le canevas partagé, l'enregistrement continuent d'y écrire pendant qu'on regarde. La main,
//! elle, n'y change rien : un geste qui modifierait le document est refusé et le dit
//! (`refuser_dans_le_passe`, 🐞 31, fiche 399). Revenir au présent efface le passé regardé — la
//! caméra, elle, n'a jamais quitté le présent : celle du passé la suit à chaque image.
//!
//! # Restaurer est un geste
//!
//! « Restaurer cet état » rend l'état même que l'aperçu montre (`Store::restaurer_l_etat_montre`, 🐞 514), et n'en
//! garde que **la différence entre l'avant et l'après**, en **un** geste :
//! ce qu'on avait écrit puis effacé en route n'est redit à personne. Il s'annule par `Ctrl+Z`, il
//! s'écrit dans l'histoire, et ce qu'il défait y reste : rien ne se perd, pas même ce qu'on
//! vient de quitter.

use crate::app::GlucoseApp;
use crate::commandes::dire::selon_la_main;
use crate::dock::temps::{JalonVu, TempsIntent};
use crate::dock::TabId;
use crate::interactions::text_entry::TextEntry;
use crate::persist::now_millis;
use glucose_core::monde::Ramenes;
use glucose_core::persist::histoire::{self, Genre, Ouvert, Vue};
use glucose_core::store::journal::Transaction;
use glucose_core::store::{Restauration, Store, Touches};
use glucose_core::types::Project;
use std::sync::Arc;
use winit::keyboard::{Key, NamedKey};

mod noeud;
mod perte;
mod regard;
mod un_noeud;
pub use noeud::CompteDuNoeud;
pub use perte::CompteDeLaPerte;

/// **Le passé qu'on regarde** (🐞 31, fiche 399) : un second Store, en lecture seule, que seul le
/// dessin lit (`vu`). Le présent ne quitte jamais `GlucoseApp::store` : les IA, l'enregistrement,
/// le canevas partagé, la télémétrie le lisent et l'écrivent pendant qu'on regarde, sans rien
/// savoir du voyage.
pub struct Voyage {
    /// L'index de l'histoire, lu à l'entrée dans le passé.
    pub ouvert: Arc<Ouvert>,
    /// L'état après `k` gestes, sa caméra suivant celle du présent à chaque image.
    pub passe: Store,
    /// Le tableau choisi dans le passé : d'un pas à l'autre, on y reste tant qu'il y est.
    pub voulu: Option<String>,
}

/// Un point du passé que le fichier ne rend pas (🐞 517) : le clic ne faisait rien, sans un mot.
pub(crate) const ILLISIBLE: &str =
    "Ce moment du passé ne se lit pas dans le fichier : essaie un autre point. Le présent n'a pas bougé.";

/// Ce qu'un geste dans le passé apprend (`refuser_dans_le_passe`).
pub(crate) const PASSE_INTOUCHABLE: &str = selon_la_main(
    concat!(
        "C'est le passé : on le regarde, on y choisit et on y copie, rien ne s'y change. \
         « Restaurer cet état » le reprend au présent (",
        crate::commandes::dire::ctrl!(),
        "+Z le défait) ; Échap revient au présent."
    ),
    "C'est le passé : on le regarde, on y choisit et on y copie, rien ne s'y change. \
     « Restaurer cet état » le reprend au présent (un toucher à deux doigts le défait) ; le geste retour revient au présent.",
);

/// Restaurer un état que rien ne sépare d'aujourd'hui : aucun geste ne se fait, et rien ne se dit « restauré ».
pub(crate) const DEJA_LE_PRESENT: &str =
    "Cet état est déjà celui d'aujourd'hui — le document est inchangé";

/// **Le Store que l'écran montre** : le passé regardé, sinon le présent. Une fonction de champs,
/// pas une méthode : le dessin l'emprunte pendant qu'il tient le rendu en écriture.
pub(crate) fn vu<'a>(present: &'a Store, voyage: &'a Option<Voyage>) -> &'a Store {
    voyage.as_ref().map_or(present, |v| &v.passe)
}

/// Ce que dit la Time Machine quand le disque refuse le dernier geste.
const ELLE_ATTEND: &str =
    "La Time Machine attend que ton disque accepte d'enregistrer ; elle reviendra d'elle-même";

impl GlucoseApp {
    /// `Ctrl+H` : ouvre ou ferme la Time Machine. La fermer revient au présent.
    pub fn basculer_la_machine(&mut self) {
        if self.dock_manager.is_open(TabId::Temps) {
            self.revenir_au_present();
            self.dock_manager.temps.nom = None;
            self.dock_manager.dismiss_tab(TabId::Temps);
        } else {
            self.dock_manager.toggle_tab(TabId::Temps);
            self.lire_l_histoire();
        }
        self.sonder();
    }

    /// Ce que le panneau demande.
    pub fn agir_dans_le_temps(&mut self, intent: TempsIntent) {
        match intent {
            TempsIntent::Reglette(k) => {
                self.dock_manager.temps.glisse = true;
                self.aller_au_point(k);
            }
            TempsIntent::Voir(k) => self.voir_le_geste(k),
            TempsIntent::CeNoeud(seul) => {
                if let Some(n) = self.dock_manager.temps.noeud.as_mut() {
                    n.seul = seul;
                }
            }
            TempsIntent::Maintenant => self.revenir_au_present(),
            TempsIntent::Restaurer => {
                if let Some(k) = self.dock_manager.temps.regarde {
                    self.restaurer_le_geste(k);
                }
            }
            TempsIntent::RestaurerLeNoeud => self.restaurer_le_noeud(),
            TempsIntent::UnBlocSeul => self.ne_regarder_que_ce_bloc(),
            TempsIntent::RestaurerLeJalon(k) => self.restaurer_le_geste(k),
            TempsIntent::CommencerAuPied => {
                self.dock_manager.temps.nom = Some(TextEntry::default());
            }
            TempsIntent::Retirer(i) => self.retirer_l_ecrit(i),
            TempsIntent::Liste(ecrits) => {
                self.dock_manager.temps.liste_des_ecrits = ecrits;
                self.dock_manager.temps.decalage = 0;
            }
            TempsIntent::Deplier(instant) => self.dock_manager.temps.deplier(instant),
            TempsIntent::Alleger => self.alleger_le_fichier(),
        }
        self.sonder();
    }

    /// **Retire l'écrit `i` de ce que les IA relisent, ou l'y remet** (RETRAIT-1, fiche 153) :
    /// une entrée de l'histoire — l'écrit y reste, éteint dans la Time Machine, et se remet d'un
    /// clic. Une IA qui y aurait écrit une erreur, ou une consigne cachée, ne la transmet plus.
    fn retirer_l_ecrit(&mut self, i: usize) {
        let Some(e) = self.dock_manager.temps.ecrits.get(i) else {
            return;
        };
        let (visee, retire) = (e.visee, !e.retire);
        let Some(ecriture) = self.disque.ecriture.as_ref() else {
            return;
        };
        ecriture.retirer(visee, retire, now_millis());
        self.dock_manager.temps.ecrits[i].retire = retire;
    }

    /// Un autre document devient le document courant : la Time Machine, si elle est ouverte,
    /// montre son histoire à lui.
    pub(crate) fn suivre_le_document(&mut self) {
        if self.dock_manager.is_open(TabId::Temps) {
            self.lire_l_histoire();
        }
    }

    /// Le point `k` de la réglette : un état du passé, ou le présent quand c'est le dernier.
    /// Rien ne se relit si c'est déjà celui qu'on regarde.
    fn aller_au_point(&mut self, k: usize) {
        if k >= self.dock_manager.temps.gestes.len() {
            self.revenir_au_present();
        } else if self.dock_manager.temps.regarde != Some(k) {
            self.voir_le_geste(k);
        }
    }

    /// **La réglette tenue suit le curseur** : le passé défile sous la main, sans relâcher.
    /// Hors de la réglette, c'est son bout le plus proche qui compte.
    pub fn glisser_la_reglette(&mut self, x: f32) {
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let ecran = self.screen_frame(largeur, hauteur);
        let Some(k) = crate::dock::point_de_la_reglette(&self.dock_manager, &self.store, ecran, x)
        else {
            return;
        };
        self.aller_au_point(k);
        self.sonder();
    }

    /// Relit l'histoire du fichier : ce que la réglette et les jalons montrent. Rien, tant
    /// que le document n'a pas de fichier — il n'a pas encore d'histoire.
    pub fn lire_l_histoire(&mut self) -> Option<Arc<Ouvert>> {
        self.consigner();
        let t = &mut self.dock_manager.temps;
        t.gestes.clear();
        // Avec le reste : les écrits d'un autre document s'y montraient, et « Retirer » visait ce fichier-ci (🐞 478).
        t.auteurs.clear();
        t.ecrits.clear();
        t.arrivee = None;
        t.absences.clear();
        t.jalons.clear();
        t.decalage = 0;
        let ecriture = self.disque.ecriture.as_mut()?;
        let Some(o) = ecriture.histoire() else {
            // Vide sans un mot, elle dirait que le document n'a pas de passé (🐞 290).
            let attend = ecriture.en_attente() > 0 && !ecriture.son_nom_est_pris();
            if attend && self.dock_manager.is_open(TabId::Temps) {
                self.ui.show_toast_a_lire(ELLE_ATTEND.to_string());
            }
            return None;
        };
        let t = &mut self.dock_manager.temps;
        t.gestes = o.gestes.iter().map(|g| g.instant).collect();
        t.arrivee = o.arrivee;
        t.absences.clone_from(&self.lancement.agents.absences);
        // Qui a fait chaque geste, et ce qu'on en a écrit (MAIN-1, NOTE-1).
        let qui = |id: u64| {
            o.auteurs
                .get(&id)
                .and_then(histoire::Auteur::en_mots)
                .unwrap_or_else(|| "toi".to_string())
        };
        t.auteurs = o.gestes.iter().map(|g| qui(g.auteur)).collect();
        t.ecrits = o
            .notes
            .iter()
            .map(|n| crate::dock::temps::EcritVu {
                geste: n.geste as usize,
                auteur: qui(n.auteur),
                texte: n.texte.clone(),
                visee: n.visee(),
                retire: o.retires.contains(&n.visee()),
            })
            .collect();
        t.jalons = o
            .jalons
            .iter()
            .map(|(apres, j)| JalonVu {
                apres: *apres,
                libelle: j.libelle.clone(),
                nomme: j.genre == Genre::Nomme,
                instant: j.instant,
                date: crate::plateforme::heure::heure_locale(j.instant),
            })
            .collect();
        t.maintenant = now_millis();
        Some(o)
    }

    /// Montre l'état du document après ses `k` premiers gestes — **à côté du présent**, jamais
    /// à sa place (🐞 31, fiche 399).
    pub fn voir_le_geste(&mut self, k: usize) {
        if self.editing_session.is_some() {
            self.commit_editing();
        }
        // L'index lu à l'entrée, s'il porte ce point ; sinon relu : le présent a pu s'écrire
        // pendant qu'on regardait (une IA, le canevas partagé).
        let ouvert = match &self.disque.voyage {
            Some(v) if k < v.ouvert.gestes.len() => v.ouvert.clone(),
            _ => match self.lire_l_histoire() {
                Some(o) => o,
                None => return,
            },
        };
        if k >= ouvert.gestes.len() {
            self.revenir_au_present();
            return;
        }
        let Some(mut projet) = self.etat_au(&ouvert, k) else {
            self.ui.show_toast_a_lire(ILLISIBLE.to_string());
            return self.sonder();
        };
        // On regarde le passé d'où l'on est : la caméra ne saute pas.
        Vue::de(&self.store.project).poser(&mut projet);
        let voulu = (self.disque.voyage.take()).and_then(|v| v.voulu);
        // Le même document, un autre instant : son identité reste (🐞 122).
        let mut passe = Store::new(self.store.project.name.clone());
        passe.identite = self.store.identite.clone();
        // Et la même main : le rideau personnel d'un autre ne s'y montre pas plus qu'au présent.
        passe.proprietaire.clone_from(&self.store.proprietaire);
        passe.appareil.clone_from(&self.store.appareil);
        passe.revoir(projet);
        passe.bump_version();
        // Ce que la main avait choisi au présent ne se montre pas sur le passé, ni sa fenêtre
        // des liens, passagère (LIEN-3).
        self.store.clear_selection();
        self.fermer_la_fenetre_des_liens();
        self.ui.noeud_survole = None;
        self.disque.voyage = Some(Voyage {
            ouvert,
            passe,
            voulu,
        });
        self.poser_le_regard();
        self.ui.au_passe = true;
        self.dock_manager.temps.regarde = Some(k);
    }

    /// L'état après `k` gestes, relu du fichier.
    fn etat_au(&self, ouvert: &Ouvert, k: usize) -> Option<Project> {
        let chemin = self.disque.ecriture.as_ref()?.chemin.clone();
        let fichier = std::fs::File::open(chemin).ok()?;
        histoire::etat_au_geste(&mut std::io::BufReader::new(fichier), ouvert, k).ok()
    }

    /// Le Store que l'écran montre (`vu`).
    pub(crate) fn vu(&self) -> &Store {
        vu(&self.store, &self.disque.voyage)
    }

    /// **Un geste dans le passé** (🐞 31, fiche 399) : rien ne s'y change — il le dit, et dit
    /// comment le reprendre. Vrai si l'on regarde le passé : le geste s'arrête là.
    pub(crate) fn refuser_dans_le_passe(&mut self) -> bool {
        if self.disque.voyage.is_none() {
            return false;
        }
        self.ui.show_toast_a_lire(PASSE_INTOUCHABLE);
        self.sonder();
        true
    }

    /// Revient au présent : il n'a jamais quitté le Store ; le passé regardé s'efface.
    pub fn revenir_au_present(&mut self) {
        if self.disque.voyage.take().is_none() {
            return;
        }
        self.ui.au_passe = false;
        self.store.preter_un_tableau(None);
        self.store.bump_version();
        self.dock_manager.temps.regarde = None;
        self.sonder();
    }

    /// Dit ce qui vient de se faire, et relit l'histoire qu'il a allongée.
    fn dire_et_relire(&mut self, message: String) {
        self.ui.show_toast(message);
        self.lire_l_histoire();
    }

    /// Fait de l'état après `k` gestes l'état présent — par un geste annulable. Si d'autres y perdraient ce que l'écran n'a pas dit,
    /// rien ne se fait : il le dit (🐞 420).
    pub fn restaurer_le_geste(&mut self, k: usize) {
        // Ce qu'on tapait entre au document d'abord : restauré, son bloc n'y est plus, et ces mots n'étaient nulle part (fiche 759).
        self.commit_editing();
        if !self.la_perte_est_annoncee(k) {
            return;
        }
        let regarde = self.store.tableau_prete().map(|b| b.id.clone());
        self.revenir_au_present();
        let message = match self.rendre_l_etat(k) {
            Some(Restauration::DejaLa) => DEJA_LE_PRESENT.to_string(),
            Some(Restauration::Faite) => {
                // L'onglet supprimé qu'on regardait est revenu : on y reste.
                if let Some(regarde) = regarde {
                    self.store.set_active_board_id(regarde);
                }
                self.signer_le_retour(k);
                let annuler = self.dire_annuler();
                format!("État du geste {k} restauré — {annuler} pour revenir à celui d'avant")
            }
            Some(Restauration::Refusee | Restauration::Abimee) => self.pourquoi_pas_restaure(),
            None => "L'histoire du document ne se relit pas — le document est inchangé".to_string(),
        };
        self.dire_et_relire(message);
    }

    /// L'état après `k` gestes, tel que la Time Machine le montre (🐞 514). Là où il ne se montre pas, ou dans un document abîmé, les
    /// gestes qui ont suivi se retournent un à un.
    fn rendre_l_etat(&mut self, k: usize) -> Option<Restauration> {
        let ouvert = self.lire_l_histoire()?;
        let retour = self.retour_au(k);
        if let Some(mut montre) = self.etat_au(&ouvert, k) {
            if let Some((depuis, _)) = &retour {
                (self.store).garder_les_mesures(&mut montre, &Touches::par(depuis));
            }
            let fait = self.store.restaurer_l_etat_montre(montre);
            if fait != Restauration::Abimee {
                return Some(fait);
            }
        }
        let (retour, ramenes) = retour?;
        if retour.is_empty() {
            return Some(Restauration::DejaLa);
        }
        if !self.store.appliquer_comme_un_geste(retour) {
            return Some(Restauration::Refusee);
        }
        self.store.laisser_a_dire(ramenes);
        Some(Restauration::Faite)
    }

    fn retour_au(&mut self, k: usize) -> Option<(Transaction, Ramenes)> {
        let ouvert = self.lire_l_histoire()?;
        let chemin = self.disque.ecriture.as_ref()?.chemin.clone();
        let fichier = std::fs::File::open(chemin).ok()?;
        histoire::retour_au_geste(&mut std::io::BufReader::new(fichier), &ouvert, k).ok()
    }

    /// **Pose ce qui s'est tapé au pied** : sur un geste du passé, sa note — le droit qu'une IA
    /// avait seule (`glucose_noter`, fiche 204) ; au présent, un jalon nommé. Le message le dit.
    pub(super) fn poser_la_saisie(&mut self) {
        let Some(entree) = self.dock_manager.temps.nom.take() else {
            return;
        };
        let texte = entree.into_text().trim().to_string();
        if texte.is_empty() {
            return;
        }
        let message = match self.dock_manager.temps.geste_a_noter() {
            Some(geste) => self.noter_le_geste(geste, &texte),
            None => self.poser_le_jalon(&texte),
        };
        self.dire_et_relire(message);
    }

    /// **Sa note sur ce geste**, signée de sa main : les IA la relisent dans l'histoire
    /// (`glucose_histoire`), comme il relit les leurs ; il la retire comme les leurs.
    fn noter_le_geste(&mut self, geste: usize, texte: &str) -> String {
        match self.noter_un_geste(Some(geste), texte) {
            Some(Ok(_)) => "Note posée sur ce geste".to_string(),
            Some(Err(e)) => format!("La note n'a pas pu se poser : {e}"),
            None => "La note n'a pas pu se poser : aucun fichier".to_string(),
        }
    }

    /// Pose le jalon nommé, au présent. Un document sans fichier en reçoit un : un jalon
    /// est un point de l'histoire, et l'histoire vit dans le fichier.
    fn poser_le_jalon(&mut self, nom: &str) -> String {
        self.revenir_au_present();
        match self.s_assurer_d_un_fichier() {
            Err(e) => format!("Le jalon n'a pas pu se poser : {e}"),
            Ok(()) => match self
                .disque
                .ecriture
                .as_mut()
                .map(|e| e.jalon(&self.store.project, Genre::Nomme, nom, now_millis()))
            {
                Some(Ok(())) => format!("Jalon « {nom} » posé"),
                Some(Err(e)) => format!("Le jalon n'a pas pu se poser : {e}"),
                None => "Le jalon n'a pas pu se poser : aucun fichier".to_string(),
            },
        }
    }

    /// **🐞 108 — la molette sur la Time Machine fait défiler sa liste** d'une ligne par cran :
    /// son pied, « + Marquer un jalon », reste à l'écran sous elle, comme « + Nouveau domaine »
    /// sous les domaines (DOM-UI-2). Une liste montrée entière la laisse passer (TIROIR-6). Rend
    /// vrai si elle l'a prise.
    pub(crate) fn molette_sur_la_machine(&mut self, delta: winit::event::MouseScrollDelta) -> bool {
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let ecran = self.screen_frame(largeur, hauteur);
        let (x, y) = (self.mouse_pos.0 as f32, self.mouse_pos.1 as f32);
        let pointeur = crate::params::Pointer { x, y };
        let sous = crate::dock::panneau_sous(&self.dock_manager, &self.store, ecran, pointeur);
        let Some((TabId::Temps, cadre)) = sous else {
            return false;
        };
        let t = &mut self.dock_manager.temps;
        let layout = crate::dock::temps::layout_temps_panel(cadre, t);
        if layout.cachees == 0 {
            return false;
        }
        let montrees = t.longueur_de_la_liste() - layout.cachees;
        let pas = crate::dock::temps::LIGNE * crate::theme::clamp_ui_scale(cadre.scale);
        let rangees = t.molette.rangees(delta, pas);
        t.defiler_la_liste(montrees, rangees);
        self.sonder();
        true
    }

    /// Les touches de la Time Machine quand elle montre le passé : `Échap` revient au présent,
    /// `←` et `→` avancent geste par geste. Rend `true` si la touche est consommée.
    pub fn touche_du_temps(&mut self, key: &Key) -> bool {
        let t = &self.dock_manager.temps;
        if t.regarde.is_none() {
            return false;
        }
        let (avant, apres) = (t.voisin(false), t.voisin(true));
        match key {
            Key::Named(NamedKey::Escape) => self.revenir_au_present(),
            Key::Named(NamedKey::ArrowLeft) => self.aller_au_point(avant),
            Key::Named(NamedKey::ArrowRight) => self.aller_au_point(apres),
            _ => return false,
        }
        self.sonder();
        true
    }
}

#[cfg(test)]
mod tests;
