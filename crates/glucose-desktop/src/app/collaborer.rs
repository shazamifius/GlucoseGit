//! **Collaborer** : le bouton ouvre la question — partager ce canevas,
//! rejoindre par son code (REJOINDRE-1), la porte aux IA publiques —, et à chaque tour de la boucle, ce qui
//! arrive de la salle entre au magasin, ce que le magasin fait partir va au fil.
//!
//! Le magasin tient la loi (`store::participation` : en attente, rejouer l'ordre de la salle, défaire
//! les siens) ; le fil, le réseau et le chiffre (`salle::lien`). Ici, rien que les relier — et le
//! dire : qui est là, ce qu'un code permet, quand deux gestes se sont croisés.

mod acces;
pub mod api;
mod appareils;
mod changer;
mod croisements;
mod ecrits;
mod effacer;
pub mod identite;
mod lecture;
mod limiter;
pub mod nommer;
mod origine;
pub mod photos;
mod portes;
mod presence;
pub mod regard;
mod rejoindre;
pub mod reprise;
mod revenir;
mod sautees;
mod videos_arrivee;
pub mod videos_posees;
pub mod videos_venues;

use crate::app::GlucoseApp;
use crate::plateforme::politique::Sortie;
#[cfg(test)]
use crate::salle::lien;
use crate::salle::lien::{Lien, Nouvelle, Ordre};
use crate::ui::question::{Reponse, Suite};
use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::Main;
use glucose_core::store::{Arrivee, Envoi};
use glucose_core::types::Project;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const PARTAGER: Reponse = Reponse::Choix(0);
const REJOINDRE: Reponse = Reponse::Choix(1);
const PORTE: Reponse = Reponse::Choix(2);
const COPIER_ECRIRE: Reponse = Reponse::Choix(3);
const COPIER_LIRE: Reponse = Reponse::Choix(4);
const COPIER_ADMIN: Reponse = Reponse::Choix(18);
const QUITTER: Reponse = Reponse::Choix(5);
const NOMMER: Reponse = Reponse::Choix(6);
/// Un curseur part au plus toutes les tant : une dizaine par seconde.
const CURSEUR: Duration = Duration::from_millis(100);
/// Un participant dont rien n'est venu depuis ne montre plus son curseur.
const SILENCE: Duration = Duration::from_secs(30);
/// Un curseur immobile repart tout de même à ce rythme : sous `SILENCE`, relié reste « là » (🐞 47).
const BATTEMENT: Duration = Duration::from_secs(10);

/// **Où en est l'entrée dans la salle.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entree {
    /// On l'a ouverte : la base est partie la première.
    Partage,
    /// On la rejoint : rien ne s'applique avant la base.
    AttendLaBase,
    /// On y revient (REVENIR-2) : la salle arrive depuis sa base, puis la fusion.
    Revient,
    /// On y est.
    Dedans,
}

impl Entree {
    /// Pas encore dedans : la salle arrive, rien n'en part.
    pub fn attend(self) -> bool {
        matches!(self, Entree::AttendLaBase | Entree::Revient)
    }
}

/// **Un autre participant**, tel qu'on le voit.
#[derive(Debug, Clone)]
pub struct Pair {
    pub nom: String,
    pub couleur: u8,
    /// Le tableau qu'il regarde et le point du monde où est sa souris.
    pub curseur: Option<(String, f64, f64)>,
    /// Ce qu'il a choisi en dernier (REGARD-1).
    pub regard: Option<regard::Regard>,
    pub vu: Instant,
    /// Ce qu'il sait lire, et si on l'a prévenu qu'il ne voit pas ce qu'on pose (🐞 99).
    pub lecture: lecture::Lecture,
}

/// **Le canevas partagé de ce Glucose.**
pub struct CanevasPartage {
    pub lien: Lien,
    pub code: Code,
    pub marque: String,
    pub nom: String,
    pub couleur: u8,
    pub entree: Entree,
    /// Les autres, par leur marque.
    pub pairs: BTreeMap<String, Pair>,
    curseur_parti: Option<(Instant, String, f64, f64)>,
    /// Le facteur des photos, et ce qu'il faut demander au prochain tour (B1).
    pub photos: photos::Photos,
    /// Le numéro que le fichier contient à coup sûr (REVENIR-2).
    pub borne: reprise::Borne,
    /// Ce que la salle a donné, pendant qu'on y revient.
    retour: Option<Box<revenir::Retour>>,
    /// La salle, par la lettre de sa base (🐞 44) ; vide tant qu'on ne l'a pas vue.
    salle: String,
    /// L'on remplit une salle trouvée vide : un autre peut le faire au même instant.
    remplit: bool,
    /// Ce que la fenêtre Collaborer dit de l'état du partage (🐞 43) : elle se récrit quand il change.
    etat_affiche: String,
    /// Qui est entré, pour l'administrateur.
    qui_entre: appareils::QuiEntre,
    /// La salle s'efface du relais (fiche 503).
    effacement: effacer::Effacement,
}

impl CanevasPartage {
    /// **Un partage qui commence** : le fil, le code, qui l'on est, où l'on en est — et le facteur
    /// des photos, qui lit le registre et confie ses lettres au fil.
    fn neuf(
        lien: Lien,
        code: Code,
        qui: photos::Qui,
        entree: Entree,
        objets: std::sync::Arc<crate::persist::objets::Objets>,
    ) -> Self {
        let photos = photos::Photos::lancer(objets, lien.expediteur(), qui.clone());
        let (marque, nom, couleur) = qui;
        Self {
            lien,
            code,
            marque,
            nom,
            couleur,
            entree,
            pairs: BTreeMap::new(),
            curseur_parti: None,
            photos,
            borne: reprise::Borne::default(),
            retour: None,
            salle: String::new(),
            remplit: false,
            etat_affiche: String::new(),
            qui_entre: Default::default(),
            effacement: Default::default(),
        }
    }
}

const PAS_DE_RESEAU: &str = "Ce Glucose n'a pas de réseau ici.";
const PAS_PARTAGE: &str = "Ce canevas n'a pas pu se partager : il reste ici, à toi seul.";
const SALLE_VIDE: &str = "Ce code ne mène encore à aucun canevas : vérifie qu'il est entier, ou \
                          demande-en un autre. Glucose attend qu'il arrive.";

/// **Les curseurs qui se montrent** : ceux des autres qui regardent ce tableau-ci, de leur couleur.
fn curseurs_sur(pairs: &[&Pair], tableau: &str) -> Vec<crate::params::CurseurDuPair> {
    pairs
        .iter()
        .filter_map(|p| {
            let (t, x, y) = p.curseur.as_ref()?;
            (t == tableau).then(|| crate::params::CurseurDuPair {
                monde: (*x, *y),
                couleur: identite::COULEURS[usize::from(p.couleur) % identite::COULEURS.len()],
                nom: p.nom.clone(),
            })
        })
        .collect()
}

/// **Une marque neuve** (ID-2) : une lettre, puis trois lettres ou chiffres, du hasard du système.
fn nouvelle_marque() -> Result<String, String> {
    const SIGNES: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
    let h: [u8; 4] = crate::plateforme::hasard::octets()?;
    let premiere = char::from(SIGNES[usize::from(h[0]) % 26]);
    let suite = h[1..]
        .iter()
        .map(|o| char::from(SIGNES[usize::from(*o) % 36]));
    Ok(std::iter::once(premiere).chain(suite).collect())
}

impl GlucoseApp {
    /// Sa réponse à la question de Collaborer.
    pub(crate) fn repondre_a_collaborer(&mut self, reponse: Reponse) {
        match reponse {
            PARTAGER | REJOINDRE if self.coupe_par_l_organisation(Sortie::Partage) => {}
            // La première fois, son nom et sa couleur d'abord (IDENTITE-2).
            PARTAGER if !self.d_abord_son_nom(nommer::Puis::Partager) => self.partager_ce_canevas(),
            REJOINDRE if !self.d_abord_son_nom(nommer::Puis::Rejoindre) => self.demander_le_code(),
            NOMMER => self.demander_son_nom(None, None),
            PORTE => self.montrer_la_porte_publique(),
            crate::app::collaborer::api::MENU => self.montrer_l_api_publique(None),
            COPIER_ECRIRE | COPIER_LIRE | COPIER_ADMIN => {
                let texte = self
                    .lancement
                    .agents
                    .partage
                    .as_ref()
                    .and_then(|cp| match reponse {
                        COPIER_ADMIN => cp.code.texte_admin(),
                        COPIER_ECRIRE => cp.code.texte_ecrire(),
                        _ => Some(cp.code.texte_lire()),
                    });
                if let Some(t) = texte {
                    let note = self.copier_un_code(t);
                    self.montrer_collaborer_avec(Some(note));
                }
            }
            QUITTER => {
                self.laisser_le_canevas();
                self.quitter_le_canevas_partage();
            }
            autre => self.repondre_aux_portes(autre),
        }
    }

    /// Copie un code ; rend ce qui s'est passé, pour la question — le code lui-même s'il n'a pas pu
    /// se copier, à recopier à la main.
    fn copier_un_code(&self, code: String) -> String {
        let copie =
            crate::interactions::presse_papiers::ouvrir().and_then(|mut a| a.ecrire(code.clone()));
        match copie {
            Ok(()) => "Code copié : donne-le à qui doit venir.".into(),
            Err(e) => format!("Le code n'a pas pu se copier ({e}) ; le voici :\n{code}"),
        }
    }

    /// **Partage ce canevas** : un code neuf, la base qui part la première, le code copié.
    fn partager_ce_canevas(&mut self) {
        if self.revenir_dans_sa_salle() {
            return;
        }
        match self.preparer_une_salle() {
            Ok(salle) => self.ouvrir_la_salle(salle),
            Err(e) => self.montrer_collaborer_avec(Some(e)),
        }
    }

    /// Une salle neuve : sa marque, son code, le fil vers elle — rien n'a encore changé ici.
    fn preparer_une_salle(&self) -> Result<(String, Code, Lien), String> {
        let prepare = nouvelle_marque().and_then(|m| {
            crate::plateforme::hasard::octets::<32>().map(|h| (m, Code::neuf_administre(h)))
        });
        let (marque, code) = prepare.map_err(|e| format!("Partager : {e}."))?;
        let lien = self.relier(code.clone(), 0).ok_or(PAS_DE_RESEAU)?;
        Ok((marque, code, lien))
    }

    /// Ce canevas part dans cette salle neuve.
    fn ouvrir_la_salle(&mut self, (marque, code, lien): (String, Code, Lien)) {
        self.terminer_les_gestes_en_cours();
        self.consigner();
        if !self.store.partager_ce_canevas(&marque) {
            return self.dire_ce_qui_arrive_au_canevas(PAS_PARTAGE.into());
        }
        let moi = identite::Identite::la_sienne(&self.disque.identite);
        let qui = (marque, moi.nom, moi.couleur as u8);
        let objets = std::sync::Arc::clone(&self.disque.objets);
        self.lancement.agents.partage = Some(CanevasPartage::neuf(
            lien,
            code.clone(),
            qui,
            Entree::Partage,
            objets,
        ));
        self.ui.porte_ouverte = true;
        self.garder_le_canevas_partage();
        self.retenir_une_salle_sans_ecrire();
        let note = code.texte_ecrire().map(|t| self.copier_un_code(t));
        self.montrer_collaborer_avec(note);
    }

    /// Le document laissé : un canevas vide attend la base, le fil part.
    pub(crate) fn commencer_a_rejoindre(&mut self, code: Code) {
        let marque = match nouvelle_marque() {
            Ok(m) => m,
            Err(e) => return self.montrer_collaborer_avec(Some(format!("Rejoindre : {e}."))),
        };
        let Some(lien) = self.relier(code.clone(), 0) else {
            return self.montrer_collaborer_avec(Some(PAS_DE_RESEAU.into()));
        };
        self.quitter_le_canevas_partage();
        self.adopter_un_document_vierge();
        let moi = identite::Identite::la_sienne(&self.disque.identite);
        let qui = (marque, moi.nom, moi.couleur as u8);
        let objets = std::sync::Arc::clone(&self.disque.objets);
        self.lancement.agents.partage = Some(CanevasPartage::neuf(
            lien,
            code,
            qui,
            Entree::AttendLaBase,
            objets,
        ));
        self.ui.porte_ouverte = true;
        self.montrer_collaborer_avec(None);
    }

    /// **Quitte le partage** : le canevas reste ici, à soi seul ; les autres continuent sans soi.
    pub(crate) fn quitter_le_canevas_partage(&mut self) {
        if self.lancement.agents.partage.take().is_some() {
            self.store.quitter_le_partage();
            self.ui.porte_ouverte = self.lancement.agents.publique.is_some();
        }
    }

    /// **À chaque tour de la boucle** : ce qui arrive entre, ce qui part s'en va.
    pub(crate) fn suivre_le_canevas_partage(&mut self) {
        self.dire_qui_est_la();
        self.tenir_le_temoin();
        let Some(cp) = self.lancement.agents.partage.as_ref() else {
            return;
        };
        // Un autre document s'est ouvert (le chargement quitte le partage) : le fil s'arrête aussi.
        if !cp.entree.attend() && self.store.partage.is_none() {
            self.lancement.agents.partage = None;
            self.ui.porte_ouverte = self.lancement.agents.publique.is_some();
            return;
        }
        self.rafraichir_la_fenetre_collaborer();
        let Some(cp) = self.lancement.agents.partage.as_ref() else {
            return;
        };
        let nouvelles = cp.lien.relever();
        let rien_d_ici = !self.is_dirty();
        for nouvelle in nouvelles {
            self.une_nouvelle(nouvelle);
        }
        if self.lancement.agents.partage.is_none() {
            return;
        }
        let version = self.store.version;
        let croises = self.store.appliquer_les_arrivees();
        // Ce que les autres écrivent n'est pas à enregistrer ici (fiche 530).
        if rien_d_ici {
            self.saved_version = self.store.version;
        }
        self.dire_les_sautees();
        let defaits = self.faire_partir();
        self.dire_qui_ne_lit_pas();
        self.demander_ce_qui_manque();
        self.tenir_la_borne();
        self.dire_les_croisements(croises, defaits);
        if self.store.version != version {
            self.sonder();
        }
        self.sortir_du_canevas_efface();
    }

    /// **Le témoin du partage** (SYNCHRO-1) : ce que le fil et la salle disent, posé dans la
    /// rangée des onglets ; elle se redessine quand il change. Le fil réveille la boucle à chaque
    /// changement d'état : le témoin ne retarde jamais.
    fn tenir_le_temoin(&mut self) {
        use crate::agents::publique::lien::EtatDuLien;
        use crate::ui::Synchro;
        let attente = self.store.partage.as_ref().map_or(0, |p| p.en_attente());
        let temoin = self
            .lancement
            .agents
            .partage
            .as_ref()
            .map(|cp| match cp.lien.etat() {
                _ if !cp.code.peut_ecrire() => Synchro::Regarde,
                EtatDuLien::Hors(_) => Synchro::Coupee(attente),
                EtatDuLien::Relie if !cp.entree.attend() => Synchro::Reliee,
                _ => Synchro::EnRoute,
            });
        if temoin != self.ui.synchro {
            self.ui.synchro = temoin;
            self.sonder();
        }
    }

    /// Une nouvelle du fil.
    fn une_nouvelle(&mut self, nouvelle: Nouvelle) {
        match nouvelle {
            Nouvelle::Lettre {
                n,
                id,
                lettre,
                vive,
            } => {
                if vive {
                    self.un_pair(&lettre);
                }
                self.une_lettre(n, id, *lettre);
            }
            Nouvelle::Curseur(lettre) => self.un_curseur(*lettre),
            Nouvelle::Passe(lettre, de) => {
                self.un_pair(&lettre);
                self.une_lettre_qui_passe_de(*lettre, de);
            }
            Nouvelle::AJour(n) => self.salle_a_jour(n),
            Nouvelle::Appareils(liste) => self.recevoir_les_appareils(liste),
            Nouvelle::Salle(mot) => self.la_salle_dit(mot),
            // Un lecteur ne fait rien partir, et une lettre se découpe : un refus dit un défaut.
            Nouvelle::Refus(pourquoi) => self.la_salle_refuse(&pourquoi),
            Nouvelle::Effacee => self.la_salle_est_effacee(),
            Nouvelle::Illisible(e) => crate::dire_erreur!("[Glucose] canevas partagé : {e}"),
            // 🐞 133 : ce document ne contiendra pas cette lettre ; sa borne s'arrête avant.
            Nouvelle::Trou(n) => self.store.un_trou(n),
            // BETA6-2 : un appareil plus neuf a écrit ce que celui-ci ne sait pas lire. Le dire,
            // jamais se taire : sans cela, un texte posé ailleurs « disparaît » sans un mot.
            Nouvelle::TropRecent(schema) => {
                crate::dire_erreur!("[Glucose] un autre appareil écrit le schéma {schema}");
                self.ui.show_toast_a_lire(
                    "Un autre appareil a une version de Glucose plus récente : ce qu'il écrit \
                     n'est pas lisible ici. Mets Glucose à jour sur cet appareil.",
                );
                self.sonder();
            }
        }
    }

    /// **La salle a tout donné** — j'entre, ou le réseau revient : mon bonjour partira, avec ce qui me
    /// manque (B1). Si l'on attend sa base et qu'elle était vide, ce code ne mène encore
    /// à aucun canevas — un code coupé, ou un partage pas encore fini. On le dit là où l'on a agi ; on
    /// continue d'attendre, la base peut encore venir.
    fn salle_a_jour(&mut self, n: u64) {
        self.sonder();
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        cp.photos.dire_bonjour();
        self.dire_mon_regard();
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if cp.entree == Entree::Revient {
            return self.revenir_quand_la_salle_est_la(n);
        }
        let attend = cp.entree == Entree::AttendLaBase;
        // Jamais par-dessus une autre question (une IA qui demande la porte, un travail à garder).
        let libre = matches!(self.ui.question, None | Some((_, Suite::Collaborer)));
        if attend && n == 0 && libre {
            self.montrer_collaborer_avec(Some(SALLE_VIDE.into()));
        }
    }

    /// **Une lettre entière** : la base qu'on attendait, un geste, ou le retour de sa propre base.
    fn une_lettre(&mut self, n: u64, id: String, lettre: Lettre) {
        let main = lettre.main_chez_moi();
        if let Corps::Ecrit { geste, texte } = lettre.corps {
            return self.un_ecrit_venu(&lettre.marque, main, geste, texte);
        }
        self.retenir_qui_pose(&main, &lettre.corps);
        let Some(entree) = self.lancement.agents.partage.as_ref().map(|cp| cp.entree) else {
            return;
        };
        match (entree, lettre.corps) {
            (Entree::AttendLaBase, Corps::Base(base)) => self.entrer_par_la_base(n, id, *base),
            (Entree::AttendLaBase, _) => {}
            (Entree::Revient, corps) => self.recueillir(n, id, main, corps),
            (_, Corps::Geste(geste)) => self.store.recevoir(Arrivee { n, id, main, geste }),
            (_, Corps::Base(_)) => self.une_base_numerotee(n, id, main, &lettre.marque),
            // Un curseur, une sélection, une photo, une demande ne viennent jamais numérotés.
            (
                _,
                Corps::Curseur { .. }
                | Corps::Selection { .. }
                | Corps::Objet { .. }
                | Corps::Demande { .. }
                | Corps::VideoDemande { .. }
                | Corps::VideoMorceau { .. }
                | Corps::Ecrit { .. }
                | Corps::Lecture { .. },
            ) => {}
        }
    }

    /// **La base est là** : elle devient le document, et l'on participe — ce qui suit s'y rejoue.
    fn entrer_par_la_base(&mut self, n: u64, id: String, base: Project) {
        self.adopter_ce_projet(base);
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if self.store.rejoindre(&cp.marque, cp.code.peut_ecrire(), n) {
            cp.entree = Entree::Dedans;
            cp.salle = id;
            self.garder_le_canevas_partage();
        }
    }

    fn un_curseur(&mut self, lettre: Lettre) {
        self.un_pair(&lettre);
        let Corps::Curseur { tableau, x, y } = lettre.corps else {
            return self.un_regard(&lettre.marque, lettre.corps);
        };
        if let Some(p) = self
            .lancement
            .agents
            .partage
            .as_mut()
            .and_then(|cp| cp.pairs.get_mut(&lettre.marque))
        {
            p.curseur = Some((tableau, x, y));
            self.sonder();
        }
    }

    /// **Ce qui part** : les gestes du magasin, écrits et confiés au fil ; son curseur, s'il a bougé.
    /// Rend combien de gestes d'un lecteur se sont défaits.
    fn faire_partir(&mut self) -> usize {
        let sortants = self.store.prendre_les_sortants();
        let defaits = self
            .store
            .partage
            .as_mut()
            .map_or(0, |p| std::mem::take(&mut p.defaits_au_lecteur));
        let curseur = self.curseur_a_partir();
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return defaits;
        };
        for s in sortants {
            let corps = match s.envoi {
                Envoi::Base(p) => Corps::Base(p),
                Envoi::Geste(g) => {
                    // Les photos que mes gestes posent partent juste après eux (B1).
                    let photos: Vec<String> = (g.images_posees().iter())
                        .flat_map(|i| i.cles_qui_voyagent())
                        .map(str::to_string)
                        .collect();
                    for cle in photos {
                        cp.photos.porter(cle);
                    }
                    Corps::Geste(g)
                }
                Envoi::Ecrit { geste, texte } => Corps::Ecrit { geste, texte },
            };
            let lettre = Lettre {
                marque: cp.marque.clone(),
                nom: cp.nom.clone(),
                couleur: cp.couleur,
                main: s.main,
                corps,
            };
            lecture::envoyer(cp, s.id, &lettre);
        }
        if let Some((tableau, x, y)) = curseur {
            let lettre = Lettre {
                marque: cp.marque.clone(),
                nom: cp.nom.clone(),
                couleur: cp.couleur,
                main: Main::Humain,
                corps: Corps::Curseur {
                    tableau: tableau.clone(),
                    x,
                    y,
                },
            };
            cp.lien.envoyer(Ordre::Curseur(lettre.ecrire()));
            cp.curseur_parti = Some((Instant::now(), tableau, x, y));
        }
        defaits
    }

    /// **Les curseurs des autres**, sur le tableau qu'on regarde, de ceux qu'on a vus récemment.
    pub(crate) fn curseurs_des_pairs(&self) -> Vec<crate::params::CurseurDuPair> {
        self.lancement
            .agents
            .partage
            .as_ref()
            .map(|cp| curseurs_sur(&cp.presents(), &self.store.project.active_board_id))
            .unwrap_or_default()
    }

    /// Sa souris dans le monde, si elle a bougé depuis le dernier curseur parti et qu'il est temps ;
    /// immobile, le même curseur repart toutes les `BATTEMENT` : être relié, c'est être là (🐞 47).
    fn curseur_a_partir(&self) -> Option<(String, f64, f64)> {
        let cp = self.lancement.agents.partage.as_ref()?;
        if cp.entree.attend() {
            return None;
        }
        let parti = cp.curseur_parti.as_ref();
        let battement = || parti.filter(|(q, ..)| q.elapsed() >= BATTEMENT);
        if !self.curseur.vu {
            return battement().map(|(_, t, x, y)| (t.clone(), *x, *y));
        }
        let vp = self.store.viewport();
        let (x, y) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        let tableau = self.store.project.active_board_id.clone();
        match parti {
            Some((_, t, px, py)) if *t == tableau && (*px, *py) == (x, y) => {
                battement().map(|_| (tableau, x, y))
            }
            Some((quand, ..)) if quand.elapsed() < CURSEUR => None,
            _ => Some((tableau, x, y)),
        }
    }
}

#[cfg(test)]
#[path = "collaborer/refus_tests.rs"]
mod refus_tests;
#[cfg(test)]
mod tests;
