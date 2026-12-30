//! **MCP-ATTENDRE — une lecture attend qu'il y ait du neuf.** Une IA qui attend une réponse relisait en boucle, et chaque
//! lecture vide lui coûtait des jetons. Sa demande reste ici, et part au geste qu'elle attend, ou quand son temps est passé.
//!
//! L'histoire ne se relit que si le fichier porte un geste de plus : attendre ne coûte rien à l'image.

use super::repondre;
use crate::agents::json::Json;
use crate::agents::Demande;
use crate::app::GlucoseApp;
use std::time::{Duration, Instant};

/// Le plus long qu'une IA de cet ordinateur attende, en secondes : une demi-heure.
const ICI_MAX: f64 = 1800.0;
/// Depuis internet : sous ce que la porte publique attend de la boucle (`ATTENTE_DE_LA_BOUCLE`).
const DU_NUAGE_MAX: f64 = 40.0;

const AUTRE_DOCUMENT: &str =
    "l'utilisateur a ouvert un autre document pendant que tu attendais : relis-le avec glucose_lire";

/// Une lecture qui attend.
pub(crate) struct Guet {
    demande: Demande,
    /// Le document qu'elle regarde, et combien de gestes il portait à sa dernière lecture.
    document: String,
    gestes: usize,
}

impl Guet {
    /// Son temps est passé si elle n'en dit aucun : elle répond.
    fn echeance(&self) -> Instant {
        self.demande.sort.echeance.unwrap_or_else(Instant::now)
    }
}

/// Jusqu'à quand cette demande veut attendre.
fn jusqu_a(d: &Demande) -> Result<Instant, String> {
    let secondes = d.appel.arguments.get("attendre").and_then(Json::as_f64);
    let Some(secondes) = secondes.filter(|s| s.is_finite() && *s >= 0.0) else {
        return Err("« attendre » est un nombre de secondes, zéro ou plus".into());
    };
    let max = match d.appel.portee.machine {
        true => ICI_MAX,
        false => DU_NUAGE_MAX,
    };
    Ok(Instant::now() + Duration::from_secs_f64(secondes.min(max)))
}

impl GlucoseApp {
    /// **Une IA attend du neuf** : ce qui l'est déjà se dit tout de suite ; sinon la demande attend le geste d'après.
    pub(crate) fn attendre_du_neuf(&mut self, mut d: Demande) {
        let echeance = match d.sort.echeance.map_or_else(|| jusqu_a(&d), Ok) {
            Ok(echeance) => echeance,
            Err(refus) => return repondre(d, Err(refus)),
        };
        let issue = self.executer_dans_sa_portee(&d.appel);
        let vide = issue.as_ref().is_ok_and(rien_de_neuf);
        if !vide || Instant::now() >= echeance {
            return repondre(d, issue);
        }
        d.sort.echeance = Some(echeance);
        d.sort.reprendre_sa_place();
        let (document, gestes) = (self.store.identite.clone(), self.gestes_du_fichier());
        self.lancement.agents.guets.push(Guet {
            demande: d,
            document,
            gestes,
        });
    }

    /// **Celles dont le moment est venu** : un geste de plus dans le fichier, ou leur temps passé. Elles reprennent la file,
    /// donc chaque vérification : l'accord a pu être retiré entre-temps.
    pub(crate) fn relever_les_guets(&mut self) {
        let gestes = self.gestes_du_fichier();
        let maintenant = Instant::now();
        let document = &self.store.identite;
        let agents = &mut self.lancement.agents;
        for g in std::mem::take(&mut agents.guets) {
            if g.document != *document {
                repondre(g.demande, Err(AUTRE_DOCUMENT.into()));
            } else if g.gestes == gestes && maintenant < g.echeance() {
                agents.guets.push(g);
            } else {
                agents.attente.push_back(g.demande);
            }
        }
        agents.guets.retain(|g| g.demande.sort.attendu());
    }

    /// Dans combien de temps la première répond, quoi qu'il arrive ; tout de suite, si un geste vient d'être écrit.
    pub(crate) fn attente_d_un_guet(&mut self) -> Option<u64> {
        let gestes = self.gestes_du_fichier();
        let maintenant = Instant::now();
        let reste = |g: &Guet| match g.gestes == gestes {
            // Une milliseconde de plus : réveillée juste avant, elle se rendormirait pour rien.
            true => (g.echeance().saturating_duration_since(maintenant)).as_millis() as u64 + 1,
            false => 1,
        };
        self.lancement.agents.guets.iter().map(reste).min()
    }

    fn gestes_du_fichier(&self) -> usize {
        let ecriture = self.disque.ecriture.as_ref();
        ecriture.map_or(0, |e| e.gestes_ecrits())
    }
}

/// Aucun nœud, ni rangé ni changé, ni rien d'autre que cette IA doive apprendre.
fn rien_de_neuf(lu: &Json) -> bool {
    matches!(lu.get("noeuds"), Some(Json::Liste(l)) if l.is_empty())
        && lu.get("retouches").is_none()
        && lu.get("retires").is_none()
}
