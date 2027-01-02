//! **« Ranger »** (ORDRE-2, fiche 587) : la commande, son entrée de menu, et `glucose_mettre_en_ordre` pour une IA. Le noyau
//! calcule ([`glucose_core::store::mettre_en_ordre`]) ; ici, le calcul quitte le fil qui dessine, puis se pose en un geste.
//!
//! **Le tableau a pu changer pendant le calcul** : le noyau refuse alors, et le calcul repart de ce qu'il est devenu. Après
//! [`ESSAIS`] refus — quelqu'un écrit sans s'arrêter —, il se fait sur place : une image longue vaut mieux que jamais.

use crate::agents::json::Json;
use crate::agents::{protocole, Demande};
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::persist::relecture::Relecture;
use crate::ui::toast::{ARevenir, Toast};
use glucose_core::persist::histoire;
use glucose_core::store::agents::Refus;
use glucose_core::store::journal::{Main, Placeur};
use glucose_core::store::mettre_en_ordre::{
    calculer, dit_le_rangement, hors_de_leur_fil, sortis, EnOrdre, Retour, Savoir,
    RANGEMENT_DEFAIT, RANGEMENT_REMIS,
};
use glucose_core::types::Board;
use std::sync::mpsc;

const ESSAIS: u8 = 3;

/// Mon rangement s'est retiré : la phrase dit ce qu'on sait, pas qui rangeait, et quoi refaire.
fn croise(par: Placeur) -> String {
    let refaire = match par {
        Placeur::Ranger => "Clique encore sur « Ranger »",
        Placeur::Revenir => "Clique encore sur « Revenir »",
        Placeur::Trier => "Clique encore sur « Trier »",
        Placeur::Colonnes => "Clique encore sur « Disposer en colonnes »",
        // Ceux-là se font aussi au clavier.
        Placeur::Aligner => "Aligne-les encore",
        Placeur::Distribuer => "Distribue-les encore",
        Placeur::Empiler => "Empile-les encore",
        Placeur::Deplacer => "Déplace-les encore",
    };
    format!("Quelqu'un a déplacé ces blocs en même temps. {refaire}.")
}

/// Un rangement qui se calcule.
pub struct OrdreEnCours {
    tableau: String,
    dans: Vec<String>,
    /// L'IA qui attend sa réponse ; aucune, c'est la main.
    pour: Option<Demande>,
    essais: u8,
    recu: mpsc::Receiver<Option<EnOrdre>>,
}

impl GlucoseApp {
    /// « Disposer en colonnes », « Ranger », ou défaire ce rangement.
    pub(crate) fn agencer(&mut self, commande: Commande) {
        match commande {
            Commande::DisposerEnColonnes => self.disposer_en_colonnes(),
            Commande::DefaireLeRangement => self.revenir_du_rangement(),
            _ => {
                if let Some(dans) = self.store.a_mettre_en_ordre() {
                    self.mettre_en_ordre(dans);
                }
            }
        }
    }

    /// **Range ces membranes**, ou tout le tableau si aucune n'est nommée.
    pub(crate) fn mettre_en_ordre(&mut self, dans: Vec<String>) {
        let tableau = self.store.project.active_board_id.clone();
        // Un lecteur l'apprend une fois, et rien ne se calcule (LECTEUR-1).
        if self.store.refuse_un_geste_sur(&tableau) {
            return;
        }
        // Un second appui pendant le calcul ne range pas deux fois.
        if self.attentes.ordres.iter().any(|o| o.pour.is_none()) {
            return;
        }
        self.calculer_l_ordre(tableau, dans, None, 0);
    }

    /// Lance le calcul sur un fil, qui réveille la boucle quand il a fini.
    fn calculer_l_ordre(
        &mut self,
        tableau: String,
        dans: Vec<String>,
        pour: Option<Demande>,
        essais: u8,
    ) {
        // Qui a écrit chaque nœud s'apprend quand son geste s'écrit : ceux de cet instant aussi.
        self.consigner();
        let (envoi, recu) = mpsc::channel();
        let savoir = self.store.savoir_ranger(&tableau);
        if let Some(copie) = self.store.board(&tableau).cloned() {
            let reveil = self.lancement.reveil.clone();
            let voulues = dans.clone();
            let chemin = self.l_histoire_prete();
            // Sans fil, le canal se ferme, et le calcul se fait sur place.
            let _ = std::thread::Builder::new()
                .name("glucose-ranger".into())
                .spawn(move || {
                    let savoir = avec_les_sortis(&copie, savoir, chemin.as_ref());
                    let _ = envoi.send(calculer(&copie, &savoir, &voulues));
                    if let Some(proxy) = &reveil {
                        let _ = proxy.send_event(());
                    }
                });
        }
        self.attentes.ordres.push(OrdreEnCours {
            tableau,
            dans,
            pour,
            essais,
            recu,
        });
    }

    /// **Pose les rangements arrivés** ; les autres attendent encore.
    pub(crate) fn poursuivre_les_ordres(&mut self) {
        if self.la_main_tient() {
            return;
        }
        for o in std::mem::take(&mut self.attentes.ordres) {
            // L'IA qui l'attendait s'est arrêtée : il ne se pose pas (🐞 524).
            if o.pour.as_ref().is_some_and(|d| !d.sort.attendu()) {
                continue;
            }
            match o.recu.try_recv() {
                Err(mpsc::TryRecvError::Empty) => self.attentes.ordres.push(o),
                Ok(ordre) => self.poser_l_ordre(o, ordre),
                Err(mpsc::TryRecvError::Disconnected) => {
                    let ordre = self.calculer_sur_place(&o.tableau, &o.dans);
                    self.poser_l_ordre(o, ordre);
                }
            }
        }
    }

    fn calculer_sur_place(&mut self, tableau: &str, dans: &[String]) -> Option<EnOrdre> {
        self.consigner();
        let chemin = self.l_histoire_prete();
        let tableau_lu = self.store.board(tableau)?;
        let savoir = self.store.savoir_ranger(tableau);
        let savoir = avec_les_sortis(tableau_lu, savoir, chemin.as_ref());
        calculer(tableau_lu, &savoir, dans)
    }

    fn l_histoire_prete(&mut self) -> Option<Relecture> {
        self.disque.ecriture.as_mut()?.pret_a_relire()
    }

    /// **Un écrit par rangement**, attaché à son geste : ce qu'il a mis en fil, pour ne pas ramener plus tard ce qu'une main en
    /// aura sorti. Un rangement qui ne bouge rien n'écrit rien.
    fn retenir_l_ordre(&mut self, ordre: &EnOrdre) {
        let rien = ordre.places.is_empty() && ordre.retournees.is_empty();
        if rien || ordre.fils == 0 {
            return;
        }
        self.ecrire_sur_ce_geste(&ordre.en_fil, &dit_le_rangement(ordre.fils));
    }

    /// Un écrit de l'IA de Glucose sur le geste qui vient de se faire, et ses sujets.
    fn ecrire_sur_ce_geste(&mut self, sujets: &[String], dit: &str) {
        self.consigner();
        if let Some(e) = self.disque.ecriture.as_mut() {
            e.rectifier(None, (sujets, dit), crate::persist::now_millis());
        }
    }

    /// **Un rangement que la salle a mis après un autre déplacement vient de se retirer** (🐞 380) : l'écrit qui le raconte, pour que
    /// « Ranger » reprenne ses nœuds, et la phrase, si c'était ma main. Un « Revenir » retiré rend son bouton ; de tout autre, il
    /// n'y a plus rien dont revenir.
    pub(crate) fn dire_les_rangements_retires(&mut self) -> Option<(String, bool)> {
        let retires = std::mem::take(&mut self.store.partage.as_mut()?.rangements.retires);
        let mut a_dire = None;
        for r in retires {
            let remis = r.par == Placeur::Revenir && !r.emporte;
            let ecrit = if remis {
                RANGEMENT_REMIS
            } else {
                RANGEMENT_DEFAIT
            };
            let rendus: Vec<String> = r.rendus.iter().map(|(_, id)| id.clone()).collect();
            self.ecrire_sur_ce_geste(&rendus, ecrit);
            match (r.main, r.par) {
                // Le message de la main ne parle pas du rangement d'une IA.
                (Main::Agent(qui), _) => {
                    (self.lancement.agents.retraits.entry(qui).or_default()).extend(r.rendus);
                }
                (_, Placeur::Revenir) => {
                    let retour = self.attentes.retour.take().filter(|_| remis);
                    self.ui.rangement = retour.or(self.ui.rangement.take());
                }
                (_, Placeur::Ranger) => self.ui.oublier_le_rangement(),
                _ => {}
            }
            if r.a_refaire {
                a_dire = Some((croise(r.par), remis && self.ui.rangement.is_some()));
            }
        }
        a_dire
    }

    fn poser_l_ordre(&mut self, o: OrdreEnCours, ordre: Option<EnOrdre>) {
        // Une copie d'avant ne se pose pas sur un tableau qui a changé : on recommence sur ce qu'il est devenu.
        let perime = (ordre.as_ref())
            .is_some_and(|r| !(self.store.board(&o.tableau)).is_some_and(|b| r.vaut_pour(b)));
        if perime && o.essais < ESSAIS {
            return self.calculer_l_ordre(o.tableau, o.dans, o.pour, o.essais + 1);
        }
        let ordre = match perime {
            true => self.calculer_sur_place(&o.tableau, &o.dans),
            false => ordre,
        };
        let Some(d) = o.pour else {
            if let Some(ordre) = ordre {
                self.ranger_sous_les_yeux(&o.tableau, &ordre);
            }
            return;
        };
        let issue = self.dans_sa_portee(&d.appel, |app| {
            app.ordre_d_un_agent(&o.tableau, &o.dans, ordre)
        });
        let _ = d.reponse.send(protocole::reponse_d_outil(&d.appel, issue));
    }

    /// Les nœuds glissent à leur place autour de ce qu'on regardait, et une ligne dit ce qui a été fait.
    fn ranger_sous_les_yeux(&mut self, tableau: &str, ordre: &EnOrdre) {
        // Dans un canevas partagé, un geste n'entre dans ma pile qu'en partant.
        self.store.partager_les_gestes();
        let rang = self.store.rang_d_annulation() + 1;
        let (fait, ancre) = self.sans_perdre_la_vue((tableau, None), |app| {
            app.en_glissant(tableau, |app| {
                app.store.appliquer_l_ordre_a_revenir(tableau, ordre)
            })
        });
        if let Some(fait) = fait {
            self.retenir_l_ordre(ordre);
            // Son geste s'écrit avant son message, qui part au premier geste écrit ensuite.
            self.consigner();
            let etendue = self.ce_qui_est_range(tableau, ordre);
            let dit = ce_qui_a_bouge(&etendue, ordre);
            let rien = ordre.places.is_empty() && ordre.retournees.is_empty();
            if !rien {
                self.montrer_si_rien_ne_se_voit(tableau, ancre.is_some());
                self.ui.rangement = Some(ARevenir { rang, fait, ancre });
            }
            let ailleurs = self.store.active_board_id() != tableau;
            self.ui.current_toast = Some(match rien || ailleurs {
                true => Toast::new(dit),
                false => Toast::a_revenir(dit),
            });
        }
        self.sonder();
    }

    /// Rien n'était sous les yeux : la vue va montrer tout le tableau, comme « Disposer en colonnes ».
    fn montrer_si_rien_ne_se_voit(&mut self, tableau: &str, tenue: bool) {
        if !tenue && self.store.active_board_id() == tableau {
            self.cadrer(false);
        }
    }

    /// **Ce qui vient d'être rangé**, nommé : un seul appui peut remuer tout un tableau.
    fn ce_qui_est_range(&self, tableau: &str, ordre: &EnOrdre) -> String {
        match ordre.membranes.as_slice() {
            [] => "Tout le tableau est rangé".to_string(),
            [(m, _)] => {
                let a = self.store.project.annotation(tableau, m);
                let titre = a.and_then(|a| a.titre_de_membrane()).unwrap_or_default();
                match titre.lines().map(str::trim).find(|l| !l.is_empty()) {
                    Some(t) => format!("« {} » est rangée", court(t)),
                    None => "La membrane est rangée".to_string(),
                }
            }
            plusieurs => format!("{} membranes sont rangées", plusieurs.len()),
        }
    }

    /// **« Revenir »**, sur le message, puis **« Défaire le rangement »** (REVENIR-1) : le dernier rangement se défait. Rien
    /// n'a été écrit depuis, c'est un `Ctrl+Z`, que `Ctrl+Y` refait. Sinon c'est un geste neuf : ce que personne n'a posé
    /// ailleurs reprend sa place, le reste ne bouge pas (REVENIR-2, fiche 595). Dans un canevas partagé, c'en est toujours un :
    /// il ne vaut que pour ce qu'il a lu, et peut se retirer (🐞 380).
    pub(crate) fn revenir_du_rangement(&mut self) {
        // Un texte qu'on écrivait est un geste de plus : il s'écrit d'abord.
        self.commit_editing();
        let Some(rangement) = self.ui.rangement.clone() else {
            return;
        };
        self.store.partager_les_gestes();
        let tableau = rangement.fait.tableau().to_string();
        let a_deux = self.store.partage.is_some();
        if !a_deux && self.store.rang_d_annulation() == rangement.rang {
            // Un nœud choisi depuis n'y change rien : c'est le rangement qui se défait.
            return self.annuler_un_geste();
        }
        if self.store.refuse_un_geste_sur(&tableau) {
            return;
        }
        self.ui.oublier_le_rangement();
        let voulu = rangement.ancre.as_deref();
        let (retour, ancre) = self.sans_perdre_la_vue((&tableau, voulu), |app| {
            app.en_glissant(&tableau, |app| {
                (app.store).revenir_d_un_ordre(&rangement.fait, rangement.rang)
            })
        });
        let Some(retour) = retour else {
            self.ui
                .show_toast("Ce tableau n'est plus là : rien n'a bougé".to_string());
            return self.sonder();
        };
        self.montrer_si_rien_ne_se_voit(&tableau, ancre.is_some());
        self.attentes.retour = a_deux.then_some(rangement);
        if !retour.en_fil.is_empty() {
            self.ecrire_sur_ce_geste(&retour.en_fil, RANGEMENT_DEFAIT);
        }
        self.ui.show_toast_a_lire(ce_qui_est_revenu(&retour));
        self.sonder();
    }

    /// **Un pas de `Ctrl+Z` dans le document.** Celui du rangement garde ce qu'on regarde à sa place, et il n'y a plus rien
    /// dont revenir : un geste fait ensuite prendrait son rang, et « Revenir » le déferait à sa place.
    pub(crate) fn defaire_sans_perdre_la_vue(&mut self) -> bool {
        let defaire = |app: &mut Self| {
            let fait = app.store.undo();
            // Ce qu'on défait se pose d'un coup, jamais en glissant (🐞 57).
            app.renderer.glissements.poser_tout();
            fait
        };
        let sommet = self.store.rang_d_annulation();
        let Some(r) = (self.ui.rangement.as_ref()).filter(|r| sommet <= r.rang) else {
            return defaire(self);
        };
        let (tableau, voulu) = (r.fait.tableau().to_string(), r.ancre.clone());
        let (fait, _) = self.sans_perdre_la_vue((&tableau, voulu.as_deref()), defaire);
        if self.store.rang_d_annulation() < sommet {
            self.ui.oublier_le_rangement();
        }
        fait
    }

    /// Ce qu'une IA demande, le calcul fait : le geste signé de son nom, et ce qu'elle en lit.
    fn ordre_d_un_agent(
        &mut self,
        tableau: &str,
        dans: &[String],
        ordre: Option<EnOrdre>,
    ) -> Result<Json, String> {
        let nom = dans.first().map_or("", String::as_str);
        let ordre = ordre.ok_or_else(|| {
            format!("« {nom} » n'est pas une membrane ici, ou porte une photo verrouillée : rien n'a bougé")
        })?;
        let pose = self
            .store
            .geste_d_agent(|s| Ok::<_, Refus>(s.appliquer_l_ordre(tableau, &ordre)))
            .map_err(|r| r.to_string())?;
        self.sonder();
        if !pose {
            return Err("le tableau a changé pendant le calcul : redemande".into());
        }
        self.retenir_l_ordre(&ordre);
        let boite = (self.store.project.annotation(tableau, nom))
            .map(|a| crate::agents::executer::boite_en_json(a.bounds()));
        Ok(Json::objet([
            ("deplaces", Json::Nombre(ordre.places.len() as f64)),
            ("fils", Json::Nombre(ordre.fils as f64)),
            ("fils_a_cheval", Json::Nombre(ordre.a_cheval as f64)),
            ("fils_tenus", Json::Nombre(ordre.tenus as f64)),
            ("boite", boite.unwrap_or(Json::Nul)),
        ]))
    }

    /// **`glucose_mettre_en_ordre`** : une membrane nommée, jamais tout son tableau par un argument oublié.
    pub(crate) fn ordre_pour_un_agent(&mut self, d: Demande) {
        let lu =
            |nom: &str| (d.appel.arguments.get(nom).and_then(Json::as_str)).map(str::to_string);
        let tableau = lu("tableau").unwrap_or_else(|| self.store.project.active_board_id.clone());
        match lu("dans") {
            Some(m) => self.calculer_l_ordre(tableau, vec![m], Some(d), 0),
            None => {
                let issue = Err("il manque « dans » : la membrane à ranger".to_string());
                let _ = d.reponse.send(protocole::reponse_d_outil(&d.appel, issue));
            }
        }
    }

    /// Le même, sans attendre : une épreuve, ou un appel qui ne passe pas par la file.
    pub(crate) fn ordre_tout_de_suite(
        &mut self,
        tableau: &str,
        dans: &str,
    ) -> Result<Json, String> {
        let dans = [dans.to_string()];
        let ordre = self.calculer_sur_place(tableau, &dans);
        self.ordre_d_un_agent(tableau, &dans, ordre)
    }
}

/// **Ce qu'une main a sorti d'un fil exprès**, lu dans l'histoire — et seulement si un nœud est hors de sa colonne : elle se
/// relit en entier.
fn avec_les_sortis(tableau: &Board, mut savoir: Savoir, histoire: Option<&Relecture>) -> Savoir {
    let dehors = hors_de_leur_fil(tableau, &savoir);
    let lue = histoire.filter(|_| !dehors.is_empty()).and_then(|la| {
        let o = histoire::ouvrir(&mut la.ouvrir().ok()?).ok()?;
        let mut fichier = std::fs::File::open(&la.chemin).ok()?;
        Some(sortis(&o, &dehors, |rang| {
            crate::agents::executer::temps::relire(&mut fichier, o.gestes[rang])
        }))
    });
    savoir.dehors = lue.unwrap_or_default();
    savoir
}

/// Un titre long se coupe : le message a d'autres mots à dire.
fn court(titre: &str) -> String {
    const LETTRES: usize = 32;
    match titre.char_indices().nth(LETTRES) {
        Some((i, _)) => format!("{}…", titre[..i].trim_end()),
        None => titre.to_string(),
    }
}

/// Ce que « Revenir » a rendu, à sa place ou à côté, ce qu'il a laissé, et ce qui s'est écarté.
fn ce_qui_est_revenu(retour: &Retour) -> String {
    let des = |n: usize, un: &str, plusieurs: &str| match n {
        0 => None,
        1 => Some(format!("1 {un}")),
        n => Some(format!("{n} {plusieurs}")),
    };
    let revenus = des(
        retour.revenus,
        "bloc revenu à sa place d'avant",
        "blocs revenus à leur place d'avant",
    );
    let reste = [
        des(
            retour.a_cote,
            "juste à côté, sa place est prise",
            "juste à côté, leur place est prise",
        ),
        des(
            retour.laisses,
            "reste où on l'a mis depuis",
            "restent où on les a mis depuis",
        ),
        des(
            retour.ecartes,
            "s'est écarté pour leur faire place",
            "se sont écartés pour leur faire place",
        ),
    ];
    let aucun = || (retour.a_cote == 0).then(|| "Aucun bloc à remettre".to_string());
    let dits = (revenus.or_else(aucun).into_iter()).chain(reste.into_iter().flatten());
    dits.collect::<Vec<_>>().join(" · ")
}

/// Ce qui vient d'être fait, en une ligne ; le bouton du message le défait. **Ce qui n'a pas pu se ranger se dit, avec sa
/// raison** : « déjà rangé » ne s'écrit que si c'est vrai.
fn ce_qui_a_bouge(etendue: &str, ordre: &EnOrdre) -> String {
    let reste = |n: usize, raison: &str, raisons: &str| match n {
        0 => None,
        1 => Some(format!("1 fil est resté, {raison}")),
        n => Some(format!("{n} fils sont restés, {raisons}")),
    };
    let restes = [
        reste(
            ordre.tenus,
            "une photo verrouillée le tient",
            "des photos verrouillées les tiennent",
        ),
        reste(
            ordre.a_cheval,
            "il est dans deux membranes",
            "chacun est dans deux membranes",
        ),
    ];
    let rien = ordre.places.is_empty() && ordre.retournees.is_empty();
    let fait = match rien && restes.iter().any(Option::is_some) {
        true => "Rien n'a bougé".to_string(),
        false if rien => ce_qui_est_fait(ordre),
        false => format!("{etendue} : {}", ce_qui_est_fait(ordre)),
    };
    let dits = std::iter::once(fait).chain(restes.into_iter().flatten());
    dits.collect::<Vec<_>>().join(" · ")
}

fn ce_qui_est_fait(ordre: &EnOrdre) -> String {
    let fils = match ordre.fils {
        0 => String::new(),
        n => format!("{}, ", dit_le_rangement(n)),
    };
    match ordre.places.len() {
        0 if ordre.retournees.is_empty() => "Déjà rangé : rien n'a bougé".to_string(),
        0 => format!("{fils}flèches remises dans le sens de la lecture"),
        1 => format!("{fils}1 bloc déplacé"),
        n => format!("{fils}{n} blocs déplacés"),
    }
}

#[cfg(test)]
#[path = "ordre_tests.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "ordre_a_deux_tests.rs"]
mod a_deux;

#[cfg(test)]
#[path = "ordre_au_doigt_tests.rs"]
mod au_doigt;
