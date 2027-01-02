//! **Les IA qui ont ta porte** : la dernière visite de chacune à côté du bouton qui la retire, la
//! plus ancienne d'abord (fiche 495, le reproche 56). Un accès qui dure n'a pas de fin ; Glucose
//! n'en choisit pas une au hasard, il montre lequel ne sert plus.
//!
//! Deux fenêtres montrent cette liste : « Les IA qui ont ta porte », et « Les accès à ce document »
//! de Collaborer. Chacune la compose, y répond et la rouvre par ce fichier.

use super::documents::dire_les_introuvables;
use super::sa_membrane::d_un_autre;
use super::tues::a_redemande;
use super::une_ligne_par_ia;
use crate::agents::porte;
use crate::agents::publique::accords::{self, Accord, Duree};
use crate::app::agents::a_present;
use crate::app::GlucoseApp;
use crate::persist::documents::MONTRES;
use crate::plateforme::politique::{self, Sortie};
use crate::ui::question::{Famille, Precision, Question, Reponse, Suite};
use std::sync::PoisonError;

/// Les rangées « ↑ / ↓ » d'une liste plus longue que l'écran.
const PLUS_HAUT: Reponse = Reponse::Choix(31);
const PLUS_BAS: Reponse = Reponse::Choix(32);

/// Ce que retirer fait, dit au-dessus des boutons.
const PROMESSE: &str = "À droite, la dernière visite de chacune, la plus ancienne d'abord. Une IA retirée perd sa clé à la seconde : sa prochaine demande est refusée, et elle devra te redemander un accès.";
const PERSONNE: &str = "Aucune IA n'a d'accès.";
/// Pourquoi aucun bouton ne retire, dans une seconde fenêtre.
const AILLEURS: &str =
    "Un autre Glucose ouvert tient l'accès des IA : c'est dans sa fenêtre que ces IA se retirent.";

/// Une rangée de la liste.
enum Rangee<'a> {
    Ia(&'a Accord),
    /// Une IA qui a d'autres documents, et à qui celui-ci a été refusé (ACCES-6).
    PasIci(&'a Accord),
    /// Une adresse refusée, et combien de fois elle a redemandé (TUES-1).
    Refusee(String, u32),
}

impl Rangee<'_> {
    fn cle(&self) -> String {
        match self {
            Rangee::Ia(a) | Rangee::PasIci(a) => a.client_id.clone(),
            Rangee::Refusee(hote, _) => hote.clone(),
        }
    }

    /// Sa question peut se rouvrir : un accès d'avant, ou ce document refusé.
    fn attend(&self, a: &Accord) -> bool {
        matches!(self, Rangee::PasIci(_)) || a.attend_sa_reponse()
    }

    /// Son bouton, la liste qui y répond, et ce qui se lit à côté.
    fn bouton(&self, maintenant: u64) -> (String, Famille, String) {
        match self {
            // Sa question propose aussi de le lui reprendre.
            Rangee::Ia(a) | Rangee::PasIci(a) if self.attend(a) => (
                format!("Répondre à {}", a.signature()),
                Famille::IaARepondre,
                a.visite(maintenant),
            ),
            Rangee::Ia(a) | Rangee::PasIci(a) => (
                format!("Retirer {}", a.signature()),
                Famille::IaARetirer,
                a.visite(maintenant),
            ),
            Rangee::Refusee(hote, fois) => (
                format!("Laisser {hote} redemander"),
                Famille::AdresseRefusee,
                a_redemande(*fois),
            ),
        }
    }

    /// La visite se lit à côté du bouton ; ici, ce que l'accès permet.
    fn permis(&self, maintenant: u64) -> String {
        match self {
            Rangee::Ia(a) | Rangee::PasIci(a) => {
                let attend = match self {
                    Rangee::PasIci(_) => " ; tu lui as refusé le document ouvert",
                    _ if a.attend_sa_reponse() => " ; attend ta réponse, et ne fait rien d'ici là",
                    _ => "",
                };
                let (permis, manque) = (a.permis(maintenant), dire_les_introuvables(a));
                format!("• {} : {permis}{manque}{attend}", a.signature())
            }
            Rangee::Refusee(hote, _) => {
                format!("• {hote} : n'a pas d'accès, et ne pose plus de question")
            }
        }
    }
}

/// **Les IA montrées** : où commence la fenêtre, sa hauteur, et l'IA de chaque bouton — par son
/// identité, ou son adresse si elle est refusée, jamais par son rang : la porte vit pendant qu'on lit la liste.
#[derive(Default)]
pub(crate) struct Montrees {
    debut: usize,
    place: usize,
    clients: Vec<String>,
}

impl Montrees {
    /// La liste s'ouvre à son début.
    pub(crate) fn au_debut(&mut self) {
        self.debut = 0;
    }
}

/// **La liste, composée** : ce que chaque IA peut faire, ses boutons, la visite à côté de chacun.
pub(crate) struct Liste {
    /// Vide si aucune IA n'a la porte ; sans bouton, il dit pourquoi.
    pub(crate) texte: String,
    /// Aucune IA n'a la porte ; une adresse refusée peut s'y lire quand même.
    pub(crate) personne: bool,
    pub(crate) choix: Vec<(String, Reponse)>,
    pub(crate) precisions: Vec<(Reponse, Precision)>,
}

impl Liste {
    /// **Ce qu'Entrée donne** : la première réponse, sauf quand elle retire une IA — la dernière
    /// alors, qui ne change rien (POPUP-1).
    pub(crate) fn evidence(&self) -> usize {
        let retire = |r: &Reponse| self.precisions.iter().any(|(p, _)| p == r);
        match self.choix.first() {
            Some((_, r)) if retire(r) => self.choix.len() - 1,
            _ => 0,
        }
    }
}

/// Les unes, puis les autres, s'il y en a.
fn a_la_suite(unes: String, autres: &str) -> String {
    match (unes.is_empty(), autres.is_empty()) {
        (_, true) => unes,
        (true, _) => autres.into(),
        _ => format!("{unes}\n\n{autres}"),
    }
}

impl GlucoseApp {
    /// **Les IA qui ont la porte**, celle qui n'a plus donné signe depuis le plus longtemps d'abord.
    pub(super) fn les_ia_de_la_porte(&self) -> Result<Vec<Accord>, String> {
        let mut accords = self.etat_de_la_porte()?.accords;
        accords.sort_by_key(Accord::dernier_signe);
        Ok(accords)
    }

    /// **Un autre Glucose tient-il la porte ?** Elle est ouverte sur le disque, pas ici, et il
    /// répond — ou bien une seconde fenêtre l'a ouverte après nous : tenant la porte locale, nous
    /// l'aurions rouverte au lancement, sauf coupée par l'administrateur. Lui seul peut retirer : il
    /// récrirait le fichier avec l'IA dedans. Le téléphone, sans porte locale, est seul.
    fn un_autre_tient_la_porte(&self) -> bool {
        let agents = &self.lancement.agents;
        if agents.publique.is_some() || !self.etat_de_la_porte().is_ok_and(|e| e.ouverte) {
            return false;
        }
        match agents.porte_d_un_autre.as_deref() {
            Some(nom) => porte::connecter(nom).is_ok(),
            None => agents.tient_la_porte() && !politique::coupe(Sortie::IaDuNuage),
        }
    }

    /// **Compose la liste**, en `place` IA au plus ; les autres se joignent par « ↑ » et « ↓ ».
    pub(crate) fn lister_les_ia(&mut self, place: usize) -> Liste {
        let (accords, illisible) = match self.les_ia_de_la_porte() {
            Ok(accords) => (accords, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let ailleurs = self.un_autre_tient_la_porte();
        let place = place.max(1);
        let refusees = self.lancement.agents.acces.tues.insistantes();
        // L'autre Glucose tient aussi les refus de sa porte.
        let refusees = refusees.filter(|_| !ailleurs && illisible.is_none());
        let refusees: Vec<Rangee> = refusees
            .map(|(hote, fois)| Rangee::Refusee(hote.into(), fois))
            .collect();
        let personne =
            accords.is_empty() && illisible.is_none() && self.les_ia_du_canevas().is_empty();
        let ici = self.document_tenu();
        let tues = &self.lancement.agents.acces.tues;
        let pas_ici = |a: &Accord| {
            let ailleurs = d_un_autre(a, ici.as_deref()).is_some()
                || (a.lesquels()).is_some_and(|ou| !ou.couvre(ici.as_deref()));
            ailleurs && tues.se_tait_ici(&a.hote, ici.as_deref())
        };
        let mut rangees: Vec<Rangee> = (accords.iter())
            .map(|a| match pas_ici(a) {
                true => Rangee::PasIci(a),
                false => Rangee::Ia(a),
            })
            .collect();
        rangees.extend(refusees);
        let dernier = rangees.len().saturating_sub(1);
        let montrees = &mut self.lancement.agents.ia_montrees;
        let debut = montrees.debut.min(dernier) / place * place;
        let fin = (debut + place).min(rangees.len());
        let vues = &rangees[debut..fin];
        *montrees = Montrees {
            debut,
            place,
            clients: vues.iter().map(Rangee::cle).collect(),
        };
        let maintenant = a_present();
        let (mut choix, mut precisions) = (Vec::new(), Vec::new());
        if debut > 0 {
            choix.push((format!("↑  {debut} plus haut"), PLUS_HAUT));
        }
        for (i, r) in vues.iter().enumerate().filter(|_| !ailleurs) {
            let (dit, famille, texte) = r.bouton(maintenant);
            let reponse = Reponse::De(famille, i);
            choix.push((dit, reponse));
            let precision = Precision {
                texte,
                ..Default::default()
            };
            precisions.push((reponse, precision));
        }
        if fin < rangees.len() {
            choix.push((format!("↓  {} plus bas", rangees.len() - fin), PLUS_BAS));
        }
        let texte = if let Some(e) = illisible {
            format!("On ne sait pas qui a un accès : {e}.")
        } else if ailleurs && !vues.is_empty() {
            let vues = vues.iter().filter_map(|r| match r {
                Rangee::Ia(a) | Rangee::PasIci(a) => Some(*a),
                Rangee::Refusee(..) => None,
            });
            format!("{}\n\n{AILLEURS}", une_ligne_par_ia(vues))
        } else {
            let permis = vues.iter().map(|r| r.permis(maintenant));
            permis.collect::<Vec<_>>().join("\n")
        };
        let texte = a_la_suite(texte, &self.celles_du_document());
        Liste {
            texte,
            personne,
            choix,
            precisions,
        }
    }

    /// **« Les IA qui ont ta porte »**, chacune à retirer d'un clic.
    pub(crate) fn montrer_les_ia(&mut self) {
        self.lancement.agents.ia_montrees.au_debut();
        self.redire_les_ia("");
    }

    /// La même fenêtre, relue, sous ce qui vient d'avoir lieu.
    pub(super) fn redire_les_ia(&mut self, note: &str) {
        // « Fermer » prend une rangée.
        let mut liste = self.lister_les_ia(MONTRES - 1);
        liste.choix.push(("Fermer".into(), Reponse::Annuler));
        let texte = match (liste.texte.as_str(), liste.precisions.is_empty()) {
            ("", _) => PERSONNE.to_string(),
            (refusees, _) if liste.personne => format!("{PERSONNE}\n\n{refusees}"),
            (pourquoi, true) => pourquoi.to_string(),
            (permis, false) => format!("{PROMESSE}\n\n{permis}"),
        };
        let question = Question {
            titre: "Les IA qui ont un accès".into(),
            texte: sous_la_note(note, texte),
            focus: liste.evidence(),
            choix: liste.choix,
            precisions: liste.precisions,
            ..Default::default()
        };
        self.demander(question, Suite::RetirerUneIa);
    }

    /// Sa réponse à « Les IA qui ont ta porte » : la fenêtre se rouvre, et dit ce qui a eu lieu.
    pub(crate) fn retirer_une_ia(&mut self, reponse: Reponse) {
        if let Some(note) = self.repondre_a_la_liste(reponse) {
            self.redire_les_ia(&note);
        }
    }

    /// **Sa réponse à la liste**, d'où qu'elle soit ouverte : une IA retirée, ou la fenêtre
    /// déplacée. Rend ce qu'il faut en dire (rien, pour un déplacement) ; `None` si la réponse n'est
    /// pas pour elle.
    pub(crate) fn repondre_a_la_liste(&mut self, reponse: Reponse) -> Option<String> {
        let montrees = &mut self.lancement.agents.ia_montrees;
        match reponse {
            PLUS_HAUT => montrees.debut = montrees.debut.saturating_sub(montrees.place),
            PLUS_BAS => montrees.debut += montrees.place,
            Reponse::De(Famille::IaARepondre, rang) => {
                let client = montrees.clients.get(rang)?.clone();
                self.rouvrir_la_question_d_avant(&client);
                return None;
            }
            Reponse::De(Famille::IaARetirer, rang) => {
                let client = montrees.clients.get(rang)?.clone();
                return self.retirer_ou_demander_lequel(&client);
            }
            Reponse::De(Famille::AdresseRefusee, rang) => {
                let hote = montrees.clients.get(rang)?.clone();
                self.lancement.agents.acces.tues.laisser_demander(&hote);
                return Some(format!(
                    "{hote} peut redemander : recommence depuis ton IA, et la question reviendra."
                ));
            }
            _ => return None,
        }
        Some(String::new())
    }

    /// **Retire cette IA** : sa clé, ce qu'elle a en route, et ce qu'elle avait déjà demandé. Porte
    /// ouverte ou fermée ; rend ce qui a vraiment eu lieu.
    pub(super) fn retirer_l_ia(&mut self, client_id: &str) -> String {
        // La liste a pu s'ouvrir avant la porte de l'autre.
        if self.un_autre_tient_la_porte() {
            return AILLEURS.into();
        }
        let fichier = &self.disque.porte_publique;
        let ouverte = self.lancement.agents.publique.as_ref();
        let (retiree, ecrit) = match ouverte {
            Some(l) => {
                let mut g = l.guichet.lock().unwrap_or_else(PoisonError::into_inner);
                let retiree = g.retirer(client_id);
                // Un accord d'une fois n'est jamais sur le disque : rien à y retirer.
                let ecrit = match &retiree {
                    Some(a) if a.duree == Duree::CetteFois => Ok(()),
                    _ => accords::enregistrer(fichier, &g.etat),
                };
                (retiree, ecrit)
            }
            None => match accords::charger(fichier) {
                Ok(mut etat) => {
                    let retiree = etat.retirer(client_id);
                    let ecrit = accords::enregistrer(fichier, &etat);
                    (retiree, ecrit)
                }
                Err(e) => (None, Err(e)),
            },
        };
        let ouverte = ouverte.is_some();
        let signature = retiree.map(|a| a.signature());
        if let Some(s) = &signature {
            self.refuser_les_appels_du_nuage(s);
        }
        let qui = signature.map_or_else(|| "Cette IA".to_string(), |s| format!("« {s} »"));
        match ecrit {
            Ok(()) => format!("{qui} n'a plus d'accès."),
            Err(e) if ouverte => format!(
                "{qui} n'a plus d'accès, mais le disque ne l'a pas noté ({e}) : au prochain lancement, elle l'aurait encore."
            ),
            Err(e) => format!("{qui} a encore son accès : le disque ne l'a pas retiré ({e})."),
        }
    }

    /// **Une visite pendant que la liste est ouverte** se dit à sa rangée, qui ne bouge pas : l'ordre
    /// se refait à la prochaine ouverture, jamais sous le doigt.
    pub(super) fn redire_les_visites(&mut self) {
        let agents = &self.lancement.agents;
        let Some(l) = &agents.publique else {
            return;
        };
        let Some((q, Suite::RetirerUneIa | Suite::Collaborer)) = &mut self.ui.question else {
            return;
        };
        let g = l.guichet.lock().unwrap_or_else(PoisonError::into_inner);
        let maintenant = a_present();
        let visite = |reponse: Reponse| {
            let Reponse::De(Famille::IaARetirer | Famille::IaARepondre, rang) = reponse else {
                return None;
            };
            let client = agents.ia_montrees.clients.get(rang)?;
            let accord = g.etat.accords.iter().find(|a| a.client_id == *client)?;
            Some(accord.visite(maintenant))
        };
        let mut change = false;
        for (reponse, precision) in &mut q.precisions {
            if let Some(dite) = visite(*reponse).filter(|v| *v != precision.texte) {
                precision.texte = dite;
                change = true;
            }
        }
        drop(g);
        if change {
            self.sonder();
        }
    }
}

/// Le texte d'une fenêtre, sous ce qui vient d'avoir lieu.
pub(crate) fn sous_la_note(note: &str, texte: String) -> String {
    if note.is_empty() {
        return texte;
    }
    format!("{note}\n\n{texte}")
}

#[cfg(test)]
mod tests;
