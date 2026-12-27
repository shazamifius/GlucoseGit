//! **Les gestes d'un seul nœud** : `glucose_histoire` avec `noeud`. Un document en compte des dizaines de milliers ; la moitié
//! de ses nœuds, moins de quinze. Une IA qui cherche ce qu'un texte disait hier ne lit donc que les siens.
//!
//! Il faut relire toute l'histoire pour les trouver, bien plus longtemps qu'une image : la demande se prépare dans la boucle,
//! et se lit sur un fil, qui répond.

use super::neuf::changements;
use super::temps::{auteur_en_json, ecrits_du_geste, marquer, relire, DERNIERS};
use super::Args;
use crate::agents::json::Json;
use crate::agents::lecture::premiere_phrase;
use crate::agents::protocole::reponse_d_outil;
use crate::agents::Demande;
use crate::app::collaborer::reprise::absence::{date_d_un_geste, Absence};
use crate::app::GlucoseApp;
use glucose_core::persist::histoire::{Auteur, Ouvert};
use glucose_core::store::journal::{Effet, Suivi, Transaction};
use std::sync::Arc;

/// Ce qu'une réponse pèse au plus, en octets : au-delà, elle dit où reprendre. Un geste au moins y est, si long soit-il.
const TAILLE_MAX: usize = 20_000;

/// Une demande prête à lire hors de la boucle : l'histoire, son fichier, et le nœud tel qu'il est aujourd'hui.
pub(super) struct Lecture {
    histoire: Arc<Ouvert>,
    fichier: std::fs::File,
    suivi: Suivi,
    lecteur: Option<Auteur>,
    nombre: usize,
    /// Ne rendre que les gestes d'avant ce rang.
    avant: usize,
    /// Les gestes qui portent l'heure d'un retour, et non la leur.
    absences: Vec<Absence>,
}

/// Ce qu'un geste a fait au nœud : là avant, là après, et ce qu'il disait.
struct Fait {
    avant: bool,
    apres: bool,
    /// Le geste le nomme. Sinon il l'a seulement déplacé, ou emporté avec son tableau.
    nomme: bool,
    textes: [Option<String>; 2],
}

impl GlucoseApp {
    /// **Prépare la lecture** des gestes de ce nœud.
    pub(super) fn preparer_un_noeud(&mut self, a: &Args<'_>) -> Result<Lecture, String> {
        let id = a.requis("noeud")?;
        let histoire = self
            .lire_l_histoire()
            .ok_or("ce document n'a pas encore d'histoire : aucun geste n'y a été fait")?;
        let chemin = (self.disque.ecriture.as_ref())
            .map(|e| e.chemin.clone())
            .ok_or("ce document n'a pas de fichier")?;
        Ok(Lecture {
            fichier: std::fs::File::open(&chemin).map_err(|e| e.to_string())?,
            suivi: Suivi::de(&self.store.project, id),
            absences: self.lancement.agents.absences.clone(),
            lecteur: Auteur::d_une_main(&self.store.journal.main),
            nombre: a.nombre("nombre").map_or(DERNIERS, |n| n.max(1.0) as usize),
            avant: (a.nombre("avant")).map_or(usize::MAX, |n| n.max(0.0) as usize),
            histoire,
        })
    }

    /// **Une IA demande les gestes d'un nœud** : préparés ici, lus sur un fil, qui répond.
    pub(crate) fn un_noeud_pour_un_agent(&mut self, d: Demande) {
        let prete = self.signer_du_nom_de(&d.appel.client, |app| {
            app.preparer_un_noeud(&Args(&d.appel.arguments))
        });
        let Demande { appel, reponse, .. } = d;
        let (appel_du_fil, reponse_du_fil) = (appel.clone(), reponse.clone());
        let fil = std::thread::Builder::new()
            .name("glucose-un-noeud".into())
            .spawn(move || {
                let issue = prete.and_then(Lecture::lire);
                let _ = reponse_du_fil.send(reponse_d_outil(&appel_du_fil, issue));
            });
        if let Err(e) = fil {
            let issue = Err(format!(
                "Glucose n'a pas pu ouvrir un fil pour lire l'histoire : {e}"
            ));
            let _ = reponse.send(reponse_d_outil(&appel, issue));
        }
    }
}

impl Lecture {
    /// **Remonte toute l'histoire** et rend les gestes du nœud, les plus récents d'abord.
    pub(super) fn lire(mut self) -> Result<Json, String> {
        let o = Arc::clone(&self.histoire);
        let (mut total, mut taille) = (0, 0);
        let (mut gestes, mut suite) = (Vec::new(), None);
        for rang in (0..o.gestes.len()).rev() {
            // Un geste sauté fausserait le rang du nœud dans tous ceux d'avant.
            let geste = relire(&mut self.fichier, o.gestes[rang])
                .ok_or_else(|| format!("le geste {rang} ne se relit pas"))?;
            let Some(fait) = self.remonter(&geste.transaction) else {
                continue;
            };
            total += 1;
            if rang >= self.avant || suite.is_some() {
                continue;
            }
            let dit = self.en_json(rang, fait);
            let poids = dit.ecrire().len();
            if gestes.len() == self.nombre || (!gestes.is_empty() && taille + poids > TAILLE_MAX) {
                suite = Some(rang + 1);
                continue;
            }
            taille += poids;
            gestes.push(dit);
        }
        if total == 0 {
            let id = self.suivi.id();
            return Err(format!("aucun geste de cette histoire ne touche « {id} »"));
        }
        let mut champs = vec![
            ("noeud", Json::texte(self.suivi.id())),
            ("total", Json::Nombre(total as f64)),
            ("gestes", Json::Liste(gestes)),
        ];
        if let Some(rang) = suite {
            champs.push(("suite", Json::Nombre(rang as f64)));
        }
        if self.suivi.existe() {
            champs.push(("deja_la", Json::Bool(true)));
        }
        Ok(Json::objet(champs))
    }

    /// Remonte d'un geste, et dit ce qu'il a fait au nœud, s'il l'a touché.
    fn remonter(&mut self, geste: &Transaction) -> Option<Fait> {
        let apres = self.suivi.existe();
        if !self.suivi.remonter(geste) {
            return None;
        }
        let mut fait = Fait {
            avant: self.suivi.existe(),
            apres,
            nomme: false,
            textes: [None, None],
        };
        for effet in geste.effets() {
            let Effet::Noeud(t) = effet else { continue };
            if t.id == self.suivi.id() {
                let [avant, apres] = t.textes;
                if !fait.nomme {
                    fait.textes[0] = avant;
                }
                fait.textes[1] = apres;
                fait.nomme = true;
            }
        }
        Some(fait)
    }

    /// Un geste du nœud : son rang, sa date, son auteur, ce qu'il lui a fait, et ce qu'on en a écrit.
    fn en_json(&self, rang: usize, fait: Fait) -> Json {
        let o = &*self.histoire;
        let repere = o.gestes[rang];
        let date = date_d_un_geste(&self.absences, rang, repere.instant);
        let [avant, apres] = &fait.textes;
        let recrit = fait.avant && fait.apres && avant != apres;
        let mot = match (fait.avant, fait.apres) {
            (false, true) => "pose",
            (true, false) => "retire",
            (false, false) => "pose et retire",
            (true, true) if recrit => "change",
            (true, true) if fait.nomme => "retouche",
            (true, true) => "deplace",
        };
        let mut champs = vec![
            ("rang".to_string(), Json::Nombre(rang as f64)),
            ("date".to_string(), Json::texte(date)),
            ("auteur".to_string(), auteur_en_json(o, repere.auteur)),
            ("fait".to_string(), Json::texte(mot)),
        ];
        let dit = apres.as_deref().or(avant.as_deref());
        if self.nombre == 1 {
            champs.extend(dit.map(|t| ("texte".to_string(), Json::texte(t))));
        } else if let (true, Some(avant), Some(apres)) = (recrit, avant, apres) {
            let tout = "récrit : « nombre » 1 et « avant » ce rang plus un rendent le texte entier";
            champs.push(("changements".to_string(), changements(avant, apres, tout)));
        } else if fait.avant != fait.apres {
            let debut = dit.and_then(premiere_phrase);
            champs.extend(debut.map(|t| ("debut".to_string(), Json::texte(t))));
        }
        let ecrits = ecrits_du_geste(o, rang, self.lecteur.as_ref());
        if !ecrits.is_empty() {
            champs.push(("ecrits".to_string(), Json::Liste(ecrits)));
        }
        marquer(Json::Objet(champs), o, repere.auteur, self.lecteur.as_ref())
    }
}
