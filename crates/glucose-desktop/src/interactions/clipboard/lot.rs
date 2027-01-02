//! **Copier, couper, coller des nœuds** (fiche 51 § 2) : la sélection entière, d'une fenêtre à
//! l'autre.
//!
//! # Le piège que ce module ferme
//!
//! `Ctrl+C` ne copiait que du **texte** — le contenu des cartes, le nom interne des images —, et
//! `Ctrl+X` supprimait pourtant **toute** la sélection : couper une sélection riche la détruisait
//! sans qu'aucun collage puisse la rendre. Le lot emporte désormais tout ce que la sélection
//! emporte ([`glucose_core::store::Store::extraire_la_selection`]), images comprises, et couper
//! ne retire rien tant que le lot n'est pas **dans** le presse-papiers.
//!
//! # Rien de lourd sur le fil qui dessine (COLLER-1)
//!
//! Un lot porte les octets de ses photos : les lire, les hacher, les assembler peut prendre des
//! dizaines de millisecondes. La copie se prépare donc sur un fil à part, comme le décodage du
//! collage ; le fil qui dessine ne fait que confier le résultat au presse-papiers. Un `Ctrl+V`
//! tapé avant que la copie soit prête attend son tour au lieu de coller l'ancien contenu.
//!
//! # D'où vient un lot
//!
//! Chaque lot est daté à la nanoseconde de sa copie ([`Project::created_at`], qui ne sert à rien
//! d'autre dans un lot). Une fenêtre reconnaît ainsi le sien : il vient de **ce document**, et ses
//! liens vers les onglets et les domaines d'ici tiennent. Tout autre lot vient d'ailleurs : si un
//! de ses domaines porte un nom d'ici sans être né avec lui, le collage attend une réponse
//! ([`crate::persist::sujets`]).

mod reste;

use crate::app::GlucoseApp;
use crate::interactions::endroit::Endroit;
use crate::interactions::presse_papiers::{self, Prise};
use crate::persist::objets::Source;
use crate::persist::sujets::{pas_entre, Contenu};
use glucose_core::miroir_disque::{reconcilier::vient_de, tableaux_du_disque};
use glucose_core::persist::GlucoseFile;
use glucose_core::store::journal::Origine;
use glucose_core::store::{inventaire, Inventaire, Provenance, Reponses};
use glucose_core::types::{AssetStore, Domain, Project};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// Ce qui se prépare hors du fil qui dessine, et ce qu'il faut s'en rappeler.
#[derive(Default)]
pub struct Echanges {
    copie: Option<Copie>,
    /// Les `Ctrl+V` dont la lecture n'est pas revenue (🐞 305).
    pub(super) collages: Vec<super::collage::Collage>,
    /// Une `Entrée` qui attend l'un d'eux : dans quel texte, et ce qu'elle validera (COLLER-5).
    pub(super) validation: Option<(super::collage::Cible, super::collage::place::Valider)>,
    /// Un `Ctrl+V` arrivé pendant que la copie se préparait : où il visait.
    collage_attendu: Option<Endroit>,
    /// La date du dernier lot copié ici, et le document d'où il venait.
    derniere_copie: Option<(i64, Option<PathBuf>)>,
    /// Ses vidéos gardées à côté que la main d'ici a posées : collées ailleurs, elles le restent.
    ses_videos: Vec<String>,
    /// Un plugin qu'un fil va chercher (fiche 258).
    pub(crate) plugin: Option<crate::app::plugins::EnRoute>,
}

impl Echanges {
    /// Ce qui se collait ne se colle plus ; ce qui se coupait part au presse-papiers, et reste où il est.
    ///
    /// Un endroit d'un tableau sait de quel document il est, et dira à l'arrivée qu'il l'a perdu. Un texte n'a que
    /// son nom, que le document suivant peut porter aussi : celui-là s'oublie tout de suite.
    pub fn quitter_le_document(&mut self) {
        self.collages
            .retain(super::collage::Collage::vise_un_tableau);
        self.validation = None;
        self.collage_attendu = None;
        if let Some(copie) = &mut self.copie {
            copie.a_retirer = None;
        }
    }

    /// **Un `Ctrl+V` pendant que la copie se prépare** attend son tour ; faux s'il n'y en a pas.
    pub(super) fn attendre_la_copie(&mut self, endroit: &Endroit) -> bool {
        if self.copie.is_some() {
            self.collage_attendu = Some(endroit.clone());
        }
        self.copie.is_some()
    }

    /// Un collage attend-il une application lente ?
    pub fn un_collage_tarde(&self) -> bool {
        self.collages.iter().any(|c| c.tarde)
    }

    /// Une copie ou un collage se prépare-t-il ?
    pub fn en_cours(&self) -> bool {
        self.copie.is_some() || !self.collages.is_empty() || self.plugin.is_some()
    }
}

/// **Un lot lu, pas encore posé** : ce qu'il porte, où il visait, et d'où il vient.
pub(crate) struct LotLu {
    fichier: GlucoseFile,
    endroit: Endroit,
    pub(crate) provenance: Provenance,
}

impl LotLu {
    pub(crate) fn projet(&self) -> &Project {
        &self.fichier.project
    }

    pub(crate) fn domaines(&self) -> &[Domain] {
        &self.fichier.project.domains
    }
}

struct Copie {
    /// La sélection sous toutes ses formes, rassemblée sur un fil à part (COPIER-1).
    recu: Receiver<super::Formes>,
    compte: usize,
    /// Couper : de quel tableau retirer ce lot, **une fois** qu'il est dans le presse-papiers.
    a_retirer: Option<(String, Arc<Project>)>,
    /// Combien de dossiers étaient choisis avec : un lot n'en porte pas (🐞 502).
    dossiers: usize,
}

/// La sélection prête à partir : voir [`GlucoseApp::preparer_le_depart`].
struct Depart {
    lot: Project,
    /// D'où viennent ses mots (fiche 561).
    origines: Vec<Origine>,
    inventaire: Inventaire,
    texte: Option<String>,
}

/// Ce qu'un fil de fond a rendu, ou pas encore.
pub(super) enum Reponse<T> {
    Prete(T),
    PasEncore,
    /// Le fil est tombé sans répondre.
    Perdue,
}

pub(super) fn recevoir<T>(recu: &Receiver<T>, attendre: bool) -> Reponse<T> {
    if attendre {
        return recu.recv().map_or(Reponse::Perdue, Reponse::Prete);
    }
    match recu.try_recv() {
        Ok(t) => Reponse::Prete(t),
        Err(TryRecvError::Empty) => Reponse::PasEncore,
        Err(TryRecvError::Disconnected) => Reponse::Perdue,
    }
}

fn maintenant_en_nanos() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX))
}

impl GlucoseApp {
    /// `Ctrl+C` et `Ctrl+X` hors saisie : la sélection entière part vers le presse-papiers.
    pub(crate) fn copy_selection(&mut self, couper: bool) {
        let board = self.store.project.active_board_id.clone();
        let Some(Depart {
            lot,
            origines,
            inventaire,
            texte,
        }) = self.preparer_le_depart(&board)
        else {
            return;
        };
        let Inventaire {
            images,
            annotations,
            ..
        } = inventaire;
        let compte = images.len() + annotations.len();
        let lot = Arc::new(lot);
        let a_retirer = couper.then(|| (board, Arc::clone(&lot)));
        let objets = Arc::clone(&self.disque.objets);
        let (envoi, recu) = channel();
        std::thread::spawn(move || {
            let _ = envoi.send(super::formes::rassembler(
                &lot,
                &objets,
                &origines,
                (texte, true),
            ));
        });
        self.echanges.copie = Some(Copie {
            recu,
            compte,
            a_retirer,
            dossiers: self.store.selected_folder_ids.len(),
        });
    }

    /// **La sélection, prête à partir** : le lot, daté pour qu'on le reconnaisse au retour,
    /// son inventaire et son texte de repli. `None` si elle n'emporte rien.
    fn preparer_le_depart(&mut self, board: &str) -> Option<Depart> {
        let mut lot = self.store.extraire_la_selection(board)?;
        let date = maintenant_en_nanos();
        lot.created_at = date;
        self.echanges.derniere_copie = Some((date, self.disque.objets.document()));
        let posees = self.registre(&self.disque.videos_posees);
        self.echanges.ses_videos = (lot.toutes_les_images())
            .filter(|i| i.video.a_cote)
            .filter_map(|i| i.src.clone().filter(|s| posees.est_posee(s)))
            .collect();
        Some(Depart {
            inventaire: inventaire(&lot),
            origines: self.store.journal.provenances.origines_de(&lot),
            lot,
            texte: self.store.selection_as_text(),
        })
    }

    /// **Les nœuds tenus sortent de la fenêtre** : ils reviennent à leur place, et ils partent
    /// dans un glisser vers une autre fenêtre (fiche 51 § 2) — le lot pour Glucose, les textes
    /// pour un traitement de texte, les images en fichiers pour Discord, un navigateur,
    /// l'explorateur (COPIER-1).
    ///
    /// Les octets se lisent ici, sur le fil qui dessine : le glisser de Windows est bloquant
    /// de toute façon, et tient la main jusqu'au lâcher. C'est la seule copie qui ne passe pas
    /// par un fil de fond, et la seule où rien d'autre ne peut se passer pendant ce temps.
    ///
    /// **L'image où les nœuds sont revenus se peint avant de partir** : pendant le geste,
    /// `winit` ne peut rien livrer à cette fenêtre, et elle resterait figée sur les nœuds tenus
    /// au bord — ce qui ressemble à des nœuds perdus (`plateforme::glisser_windows`).
    ///
    /// `ecran` : où est la main ; l'ombre des nœuds la suit (Q10, fiche 155).
    pub(crate) fn emporter_hors_de_la_fenetre(&mut self, ecran: (f64, f64)) {
        let board = self.store.project.active_board_id.clone();
        let prise = self.prise_des_noeuds(&board, ecran);
        self.abandonner_le_glisser();
        let (Some(fenetre), Some(depart)) = (self.window.clone(), self.preparer_le_depart(&board))
        else {
            return;
        };
        let formes = super::formes::rassembler(
            &depart.lot,
            &self.disque.objets,
            &depart.origines,
            (depart.texte, false),
        );
        if let Some(change) = super::formes::ce_qui_change(&depart.lot) {
            self.dire_le_depot(change);
        }
        let ombre = prise
            .filter(|_| crate::plateforme::sait_montrer_une_ombre())
            .and_then(|p| self.ombre_des_noeuds(&board, p, fenetre.scale_factor()));
        self.redraw();
        if let Err(e) = crate::plateforme::glisser_la_selection(&fenetre, formes, ombre) {
            crate::dire_erreur!(
                "[Glucose] le glisser vers une autre fenetre n'a pas pu partir : {e}"
            );
        }
        self.sonder();
    }

    /// `Ctrl+V` : pose le lot du presse-papiers, s'il en porte un. Rend `false` sinon, et le
    /// collage ordinaire — une image, un texte — prend la suite.
    pub(crate) fn coller_un_lot(&mut self, endroit: &Endroit) -> bool {
        if self.echanges.attendre_la_copie(endroit) {
            return true;
        }
        // Un lot illisible se dit, et le collage s'arrête là (🐞 151) ; aucun lot : la suite colle
        // les autres formes.
        match presse_papiers::ouvrir().and_then(|mut a| a.lot()) {
            Ok(Some(lire)) => self.coller_ce_lot(endroit.clone(), lire),
            Ok(None) => return false,
            Err(e) => self.echec_presse_papiers(e),
        }
        true
    }

    /// **Colle les octets d'un lot** lâché ici par un glisser.
    pub(crate) fn coller_ces_octets(&mut self, endroit: Endroit, octets: Vec<u8>) {
        let lot = crate::plateforme::presse_papiers::lot_deja_la(octets);
        self.coller_ce_lot(endroit, lot);
    }

    /// **Applique ce que le fond a fini.** `attendre` : les épreuves veulent le résultat ; la
    /// boucle, elle, repasse tant que [`Echanges::en_cours`] le dit.
    pub(crate) fn suivre_les_echanges(&mut self, attendre: bool) {
        if let Some(copie) = &self.echanges.copie {
            match recevoir(&copie.recu, attendre) {
                Reponse::PasEncore => {}
                Reponse::Prete(formes) => self.finir_la_copie(Some(formes)),
                Reponse::Perdue => self.finir_la_copie(None),
            }
        }
        if self.echanges.copie.is_none() {
            if let Some(endroit) = self.echanges.collage_attendu.take() {
                self.coller_un_lot(&endroit);
            }
        }
        self.suivre_les_collages(attendre, std::time::Instant::now());
    }

    /// Combien de nœuds la copie en route emporte ; elle s'arrête là, sans toucher au presse-papiers du poste.
    #[cfg(test)]
    pub(crate) fn abandonner_la_copie_pour_l_epreuve(&mut self) -> Option<usize> {
        self.echanges.copie.take().map(|c| c.compte)
    }

    /// Une copie dont le fil de fond n'a rien rendu — ce qu'une épreuve ne sait pas provoquer
    /// autrement.
    #[cfg(test)]
    pub(crate) fn finir_la_copie_pour_l_epreuve(&mut self, formes: Option<super::Formes>) {
        self.finir_la_copie(formes);
    }

    fn finir_la_copie(&mut self, formes: Option<super::Formes>) {
        let Some(copie) = self.echanges.copie.take() else {
            return;
        };
        let absentes = (formes.as_ref()).map_or_else(Vec::new, |f| f.absentes.clone());
        let ecrit = formes
            .ok_or_else(|| "la copie n'a pas abouti".to_string())
            .and_then(|f| presse_papiers::ouvrir().and_then(|mut a| a.ecrire_la_selection(f)));
        let prise = match ecrit {
            Ok(prise) => prise,
            Err(e) => {
                // Rien n'est retiré : couper sans avoir copié perdrait la sélection.
                self.echec_presse_papiers(e);
                return;
            }
        };
        self.voir_si_un_texte_se_colle();
        self.apres_la_copie(&copie, prise, &absentes);
    }

    /// **Le presse-papiers a pris la copie** : ce qui se coupait se retire, et le message le dit — ou dit pourquoi rien ne se
    /// retire, là où l'on ne fait que regarder : la copie, elle, est bien prise.
    fn apres_la_copie(&mut self, copie: &Copie, prise: Prise, absentes: &[String]) {
        if copie.a_retirer.is_some() {
            // Ce qu'on tape pendant qu'elle se prépare entre au document d'abord : son bloc a changé, il reste (🐞 683).
            self.commit_editing();
        }
        let a_retirer = (copie.a_retirer.as_ref())
            .map(|(board, lot)| (board, self.store.ce_que_le_lot_porte(board, lot, absentes)));
        let reste = (a_retirer.as_ref())
            .and_then(|(board, part)| self.pourquoi_rien_ne_se_retire(board, &part.notes));
        let coupe = a_retirer.filter(|_| reste.is_none());
        let mut dit = dire_la_copie(copie.compte, coupe.is_some(), prise);
        if let Some(raison) = &reste {
            dit = format!("{dit}. Rien n'est retiré : {raison}");
        }
        let gardes = coupe
            .as_ref()
            .and_then(|(_, part)| reste::dire_ce_qui_reste(part));
        let tout_dit = gardes.is_none() && copie.dossiers == 0;
        if let Some(gardes) = gardes {
            dit = format!("{dit}. {gardes}");
        }
        if copie.dossiers > 0 {
            dit = format!("{dit}. {}", dire_les_dossiers(copie.dossiers));
        }
        match (prise, reste) {
            (Prise::Entiere, None) if tout_dit => self.ui.show_toast(dit),
            _ => self.ui.show_toast_a_lire(dit),
        }
        if let Some((board, part)) = coupe {
            self.store.set_selected_image_ids(part.photos);
            self.store.set_selected_annotation_ids(part.notes);
            // Couper ne retire que ce que le lot porte : un dossier choisi, avant ou depuis, reste, et reste choisi (🐞 502).
            let dossiers = std::mem::take(&mut self.store.selected_folder_ids);
            self.store.delete_selected(board);
            self.store.selected_folder_ids = dossiers;
        }
        self.sonder();
    }

    /// `None` si l'on peut retirer d'ici.
    fn pourquoi_rien_ne_se_retire(&self, board: &str, notes: &[String]) -> Option<String> {
        if self.store.lecteur() {
            return Some("ton code ne fait que regarder".into());
        }
        if let Some(qui) = self.store.montre_par_un_autre(board) {
            return Some(self.seul_y_ecrit(qui));
        }
        if self.store.reprise_demandee(board) {
            return Some("ce rideau attend d'être repris".into());
        }
        if self.store.rideaux_emportes(board, notes).0 > 0 {
            return Some("un autre de tes appareils a ouvert un rideau dans cette membrane ; pour l'en retirer, supprime-la".into());
        }
        // Le rideau d'une membrane ne voyage pas dans un lot : la retirer l'emporterait sans que coller le rende (🐞 502).
        (self.store.rideaux_d_ici_emportes(board, notes) > 0).then(|| {
            "une membrane choisie porte un rideau, qu'une copie n'emporte pas ; pour la retirer, supprime-la".into()
        })
    }

    /// La copie en route, prise en entier par un presse-papiers qui n'existe pas.
    #[cfg(test)]
    pub(crate) fn copie_prise_pour_l_epreuve(&mut self) {
        let copie = self.echanges.copie.take().expect("une copie en route");
        self.apres_la_copie(&copie, Prise::Entiere, &[]);
    }

    /// Un lot lu demande à entrer sur ce tableau.
    pub(super) fn poser_un_lot_lu(&mut self, fichier: GlucoseFile, endroit: Endroit) {
        let provenance = self.provenance_du_lot(&fichier.project);
        let lot = LotLu {
            fichier,
            endroit,
            provenance,
        };
        self.faire_entrer("Blocs copiés".into(), Contenu::Lot(Box::new(lot)));
    }

    /// **Pose ce lot**, avec ce qu'on a répondu de ses domaines.
    pub(crate) fn coller_le_lot_lu(&mut self, lu: LotLu, nom: &str, reponses: &Reponses) {
        // La question des domaines a pu durer : l'endroit se relit.
        let endroit = lu.endroit.clone();
        self.poser_a(&endroit, |app, board, centre| {
            app.coller_le_lot_a((board, centre), lu, nom, reponses);
        });
    }

    fn coller_le_lot_a(
        &mut self,
        (board, centre): (&str, (f64, f64)),
        lu: LotLu,
        nom: &str,
        reponses: &Reponses,
    ) {
        let (fichier, provenance) = (lu.fichier, lu.provenance);
        let mut lot = fichier.project;
        let copie_le = lot.created_at;
        // Un lot copié d'ailleurs peut sortir du monde : ramené avant d'entrer, et dit.
        let ramenes = lot.ramener_au_monde();
        self.store.ramenes_au_monde.extend(ramenes);
        let dossier = tableaux_du_disque(&self.store.project)
            .get(board)
            .map(|r| r.to_string());
        let ou = (provenance, dossier.as_deref());
        let cles: Vec<_> = lot.toutes_les_images().map(|i| i.src.clone()).collect();
        self.accueillir_les_images(&mut lot, &fichier.assets, &fichier.manifest, ou);
        // Une clé neuve ne dit pas le nom : celui que le lot porte la suit.
        for (avant, i) in cles.iter().zip(lot.toutes_les_images()) {
            let nom = avant.as_deref().and_then(|c| fichier.noms.retenu(c));
            if let Some((nom, cle)) = nom.zip(i.src.as_deref()) {
                self.disque.objets.nommer(cle, nom);
            }
        }
        for o in fichier.origines {
            self.store.journal.provenances.apprendre(o);
        }
        // Sans message : le lot apparaît sous le curseur, sélectionné, et cela se regarde.
        let pose = (self.store).coller_un_lot(board, lot, centre, provenance, reponses);
        if pose.is_err() {
            self.ui.show_toast(pas_entre(nom));
        }
        if (self.echanges.derniere_copie.as_ref()).is_some_and(|(date, _)| *date == copie_le) {
            for src in &self.echanges.ses_videos {
                self.retenir_une_video_posee(src);
            }
        }
        self.reconnaitre_ce_qui_est_d_ici();
        self.sonder();
    }

    /// Ce lot est-il le dernier que cette fenêtre a copié, depuis ce même document ?
    fn provenance_du_lot(&self, lot: &Project) -> Provenance {
        match &self.echanges.derniere_copie {
            Some((date, document))
                if *date == lot.created_at && *document == self.disque.objets.document() =>
            {
                Provenance::CeDocument
            }
            _ => Provenance::Ailleurs,
        }
    }

    /// **Chaque image du lot reçoit une clé d'ici.** Une image de ce document garde la sienne ;
    /// des octets que le document porte déjà reprennent la clé qui les porte ; les autres
    /// entrent sous une clé faite de leur empreinte, et le scribe les scellera comme un dépôt.
    ///
    /// **Une photo d'un dossier du disque collée hors de lui** (🐞 242) prend aussi la sienne, avec les
    /// octets du moment où elle a été copiée. `dossier` : celui que le tableau où l'on colle montre.
    fn accueillir_les_images(
        &mut self,
        lot: &mut Project,
        actifs: &AssetStore,
        manifeste: &glucose_core::persist::manifest::Manifest,
        (provenance, dossier): (Provenance, Option<&str>),
    ) {
        let objets = Arc::clone(&self.disque.objets);
        let empreintes: HashMap<&str, [u8; 32]> = manifeste
            .assets
            .iter()
            .map(|a| (a.key.as_str(), a.digest))
            .collect();
        let ici: HashMap<[u8; 32], String> = self
            .store
            .project
            .toutes_les_images()
            .filter_map(|i| i.src.clone())
            .filter(|src| !Path::new(src).is_absolute())
            .filter_map(|src| Some((objets.empreinte(&src)?, src)))
            .collect();
        let accueillir = |cle: &str, sort: bool| {
            if provenance == Provenance::CeDocument && !sort && objets.source(cle).is_some() {
                return None;
            }
            let empreinte = empreintes.get(cle)?;
            Some(ici.get(empreinte).cloned().unwrap_or_else(|| {
                let nouvelle = (objets.cle_sans_chemin(cle, empreinte))
                    .unwrap_or_else(|| format!("lot:{}", hexa(empreinte)));
                if let (None, Some(octets)) = (objets.source(&nouvelle), actifs.partager(cle)) {
                    objets.poser(&nouvelle, Source::Memoire(octets));
                }
                nouvelle
            }))
        };
        // Sa photo, et l'affiche d'une vidéo gardée à côté (fiche 198 § 5).
        for img in lot.toutes_les_images_mut() {
            let sort = !img.video.a_cote
                && (img.src.as_deref()).is_some_and(|src| {
                    matches!(objets.source(src), Some(Source::Dehors(_)))
                        && dossier.is_none_or(|racine| !vient_de(src, racine))
                });
            for (cle, sort) in [(&mut img.src, sort), (&mut img.affiche, false)] {
                if let Some(nouvelle) = cle.as_deref().and_then(|c| accueillir(c, sort)) {
                    *cle = Some(nouvelle);
                }
            }
            if sort {
                img.asset = None;
            }
        }
    }
}

/// Ce qu'une copie dit, une fois prise.
fn dire_la_copie(compte: usize, coupe: bool, prise: Prise) -> String {
    let verbe = if coupe { "coupé" } else { "copié" };
    let s = if compte > 1 { "s" } else { "" };
    let dit = format!("{compte} bloc{s} {verbe}{s}");
    match prise {
        Prise::Entiere => dit,
        Prise::SansTexte => format!(
            "{dit} : à coller dans Glucose. Le texte est trop long pour les autres applications."
        ),
    }
}

/// Ce que devient un dossier choisi avec ce qui se copie ou se coupe.
fn dire_les_dossiers(n: usize) -> &'static str {
    match n {
        1 => "Le dossier choisi reste ici : une copie n'en porte pas",
        _ => "Les dossiers choisis restent ici : une copie n'en porte pas",
    }
}

fn hexa(octets: &[u8; 32]) -> String {
    octets.iter().map(|o| format!("{o:02x}")).collect()
}

/// Une copie dit ce qu'elle a pris, et où elle se colle s'il en manque.
#[test]
fn presse_android_une_copie_sans_son_texte_le_dit() {
    assert_eq!(dire_la_copie(1, false, Prise::Entiere), "1 bloc copié");
    assert_eq!(dire_la_copie(3, true, Prise::Entiere), "3 blocs coupés");
    let dit = dire_la_copie(3, false, Prise::SansTexte);
    assert!(dit.starts_with("3 blocs copiés : à coller dans Glucose."));
    assert!(dit.contains("trop long"));
}
