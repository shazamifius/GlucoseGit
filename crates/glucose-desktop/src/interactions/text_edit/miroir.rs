//! **CLAVIER-1 — le clavier du système, miroir de la saisie**.
//!
//! Le clavier d'un téléphone ne tape pas des touches : il **réécrit un texte** qu'il tient
//! lui-même (`plateforme::clavier`). Une suggestion remplace un mot entier, la correction
//! change une lettre trois mots plus tôt, la dictée pose une phrase d'un coup. Rejouer cela en
//! frappes serait deviner ; Glucose fait l'inverse — **la saisie et le clavier tiennent le
//! même état**, et chaque différence passe de l'un à l'autre :
//!
//! * ce que le clavier a changé devient **une** commande d'écriture ordinaire — la plus petite
//!   réécriture qui mène d'un texte à l'autre ([`epissure`]) —, donc s'annule mot par mot
//!   (TEXTE-UNDO-1) et s'enregistre comme une frappe ;
//! * ce que Glucose a changé lui-même (un toucher qui déplace le curseur, `Ctrl+Z`, un collage)
//!   repart au clavier, sans quoi sa prochaine réécriture partirait d'un texte périmé et
//!   défairait le geste.
//!
//! # Comparer des états, pas écouter des moments
//!
//! Le miroir ne sait pas *quand* une saisie s'ouvre ou se ferme : un clic, l'outil Texte, la
//! reprise après un plantage, un document qu'on change le font chacun à leur façon. Il compare
//! ce que la saisie est à ce que le clavier tient, à chaque tour de boucle — aucun chemin ne
//! peut l'oublier.
//!
//! # Deux mains à la fois (CLAVIER-2)
//!
//! Écrire au clavier n'est pas fait quand l'appel rend la main : la demande part dans la file
//! du fil de l'interface d'Android, et une touche peut passer avant elle. Aucun délai ne l'évite.
//! Chacun dit donc de quoi il part (`plateforme::clavier`) : le clavier refuse un envoi qui part
//! d'un état dépassé ; et ce qu'il écrit se lit toujours contre l'envoi d'où il est parti, puis se
//! **porte** dans la saisie d'à présent ([`Reecriture::portee`]). Glucose relit, puis renvoie :
//! chaque refus veut dire qu'une touche est passée, donc l'échange avance toujours.
//!
//! # Jamais le texte entier (CLAVIER-4)
//!
//! Le tampon d'Android est borné : le clavier ne tient que les alentours du curseur
//! ([`fenetre`]), et chaque état lu se comprend dans la fenêtre où il a été écrit.

pub(crate) mod champs;
mod fenetre;

use super::keys::Command;
use crate::app::GlucoseApp;
use crate::plateforme::clavier::{Clavier, Envoi, EtatDuClavier, Genre, Lu};
use crate::ui::question::Champ;
use champs::Frappe;
use fenetre::{Confie, Fenetre, Reecriture};
use glucose_core::text::selection::{Direction, Motion};
use glucose_core::text::Selection;
use std::ops::Range;

/// Ce qui se dit quand le clavier rend un texte qui n'est pas celui qu'on lui a confié.
const REFUS: &str = "Le clavier n'a pas pu rendre ce texte : rien n'a changé ici. \
                     Pour coller un long texte, passez par « Coller », dans le menu.";

/// Le clavier du système et ce que la saisie lui a confié.
#[derive(Default)]
pub struct Miroir {
    systeme: Option<Box<dyn Clavier>>,
    accord: Option<Accord>,
    /// Le numéro du dernier envoi.
    numero: u64,
    /// Un toucher dans la saisie redemande le clavier : le geste retour l'a peut-être rentré,
    /// et Android ne le dit pas.
    redemande: bool,
}

/// **Ce que le clavier écrit**, dans l'ordre où les touches se prennent : le champ d'une question
/// — elle prend tout tant qu'elle est posée (DOCUMENTS-2) —, un champ d'une ligne, puis le texte
/// d'un nœud en saisie.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Cible {
    Noeud(String),
    Champ(Genre),
    Frappe(Frappe),
}

impl Cible {
    fn genre(&self) -> Genre {
        match self {
            Cible::Noeud(_) => Genre::Texte,
            Cible::Champ(genre) => *genre,
            Cible::Frappe(f) => f.genre(),
        }
    }
}

/// Ce que Glucose voudrait que le clavier tienne.
struct Voulu<'a> {
    texte: &'a str,
    confie: Confie,
    etat: EtatDuClavier,
}

/// L'échange avec le clavier, le temps d'une saisie.
struct Accord {
    cible: Cible,
    /// Il ne sort pas de lui-même : il attend qu'on touche le champ (RECENTS-2).
    attend: bool,
    /// Ce qu'il tient de cette saisie ; rien tant qu'il n'a pas pris le premier envoi.
    tient: Option<Base>,
    /// Son rang à la dernière lecture.
    rang: u64,
    /// L'envoi qui attend sa réponse, et le rang d'où il part : un seul à la fois.
    envoye: Option<(Base, Option<u64>)>,
}

/// **D'où part ce que le clavier écrit** : un envoi, puis ce qu'on en a déjà lu.
struct Base {
    numero: u64,
    /// La saisie entière, telle que le clavier la suppose.
    texte: String,
    /// La partie qu'il en tient (CLAVIER-4).
    confie: Confie,
    etat: EtatDuClavier,
}

impl Base {
    /// **Où va le mot que le clavier compose**, en unités UTF-16 de ce qu'on veut lui confier. Rien
    /// si Glucose l'a entamé, ou s'il n'est plus dans ce que le clavier en verra.
    fn mot_dans(&self, voulu: &Voulu<'_>) -> Option<(usize, usize)> {
        let (de, a) = self.etat.composition?;
        let mot = self
            .confie
            .dans_la_saisie(&self.etat.texte, de.min(a)..de.max(a))?;
        let (retire, pose) = epissure(&self.texte, voulu.texte);
        let mot = match mot {
            m if m.end <= retire.start => m,
            m if m.start >= retire.end => {
                let ou = |o: usize| o - retire.end + retire.start + pose.len();
                ou(m.start)..ou(m.end)
            }
            _ => return None,
        };
        let mot = (voulu.confie).dans_l_extrait(&voulu.etat.texte, mot)?;
        Some((mot.start, mot.end))
    }
}

impl Miroir {
    /// Le clavier de cette plateforme ; sans lui, le miroir ne fait rien.
    pub fn brancher(&mut self, clavier: Box<dyn Clavier>) {
        self.systeme = Some(clavier);
    }

    /// Ressortir le clavier au prochain tour, s'il y a une saisie.
    pub fn redemander(&mut self) {
        self.redemande = true;
    }

    /// Une saisie est-elle confiée au clavier ?
    pub fn est_ouvert(&self) -> bool {
        self.accord.is_some()
    }

    /// Une saisie neuve : le clavier la tient, et sort sur elle — sauf s'il attend qu'on touche
    /// le champ (RECENTS-2) : le toucher le redemande.
    fn ouvrir(&mut self, cible: Cible, voulu: Voulu<'_>, attend: bool) {
        self.redemande = !attend;
        self.accord = Some(Accord {
            cible,
            attend,
            tient: None,
            rang: 0,
            envoye: None,
        });
        self.rattraper(voulu);
    }

    /// Attend-il encore qu'on touche le champ ?
    fn attend(&self) -> bool {
        self.accord.as_ref().is_some_and(|a| a.attend)
    }

    /// Est-ce cette saisie-là qu'il suit ?
    fn tient(&self, cible: &Cible) -> bool {
        self.accord.as_ref().is_some_and(|a| a.cible == *cible)
    }

    /// Ce que le clavier doit en tenir : sa fenêtre ne change que si le curseur en sort.
    fn voulu<'a>(&self, cible: &Cible, texte: &'a str, selection: Selection) -> Option<Voulu<'a>> {
        let accord = self.accord.as_ref().filter(|a| a.cible == *cible);
        let base = accord.and_then(|a| a.envoye.as_ref().map(|(b, _)| b).or(a.tient.as_ref()));
        let fenetre = (base.map(|b| b.confie.fenetre))
            .filter(|f| f.convient(texte, selection))
            .unwrap_or_else(|| Fenetre::autour(texte, selection));
        Some(Voulu {
            texte,
            confie: Confie { fenetre, selection },
            etat: fenetre.etat(texte, selection)?,
        })
    }

    /// **La même saisie, dans un autre nœud** : le clavier n'en sait rien, et ce qui s'y tape la suit.
    pub(crate) fn la_saisie_change_de_noeud(&mut self, avant: &str, apres: &str) {
        if let Some(Cible::Noeud(id)) = self.accord.as_mut().map(|a| &mut a.cible) {
            if id == avant {
                *id = apres.into();
            }
        }
    }

    /// La saisie est finie : le clavier rentre.
    fn rentrer(&mut self) {
        self.redemande = false;
        if self.accord.take().is_some() {
            if let Some(c) = &self.systeme {
                c.cacher();
            }
        }
    }

    /// **Le clavier a-t-il écrit ?** Rend d'où il est parti, si c'est de cette saisie, et ce qu'il
    /// tient à présent. Ce qui revient d'avant elle finissait dans une autre.
    fn nouveau(&mut self) -> Option<(&mut Base, EtatDuClavier)> {
        let accord = self.accord.as_mut()?;
        let Lu { etat, rang, sur } = self.systeme.as_ref()?.lire();
        if let Some((pris, _)) = accord.envoye.take_if(|(b, _)| b.numero == sur) {
            accord.tient = Some(pris);
        }
        let tient = accord.tient.as_mut()?;
        // Une touche est passée avant l'envoi : il est, ou sera, refusé.
        accord
            .envoye
            .take_if(|(_, de)| de.is_some_and(|r| r != rang));
        accord.rang = rang;
        if tient.etat.meme_saisie(&etat) {
            tient.etat.composition = etat.composition;
            return None;
        }
        Some((tient, etat))
    }

    /// Ce que Glucose a changé lui-même repart au clavier — et le clavier ressort si on l'a
    /// redemandé.
    fn rattraper(&mut self, mut voulu: Voulu<'_>) {
        let (Some(accord), Some(clavier)) = (&mut self.accord, &self.systeme) else {
            return;
        };
        if std::mem::take(&mut self.redemande) {
            accord.attend = false;
            clavier.montrer(accord.cible.genre());
        }
        if accord.attend || accord.envoye.is_some() {
            return;
        }
        if let Some(tient) = &mut accord.tient {
            if tient.etat.meme_saisie(&voulu.etat) {
                // La saisie a pu changer hors de ce qu'il en voit.
                tient.confie = voulu.confie;
                if tient.texte != voulu.texte {
                    tient.texte = voulu.texte.into();
                }
                return;
            }
        }
        voulu.etat.composition = (accord.tient.as_ref()).and_then(|t| t.mot_dans(&voulu));
        self.numero += 1;
        let rang = accord.tient.as_ref().map(|_| accord.rang);
        clavier.ecrire(Envoi {
            etat: &voulu.etat,
            numero: self.numero,
            rang,
        });
        let base = Base {
            numero: self.numero,
            texte: voulu.texte.into(),
            confie: voulu.confie,
            etat: voulu.etat,
        };
        accord.envoye = Some((base, rang));
    }
}

impl GlucoseApp {
    /// **Un tour du miroir** : à chaque fois que la boucle a vidé ses évènements.
    pub fn suivre_le_clavier(&mut self) {
        self.recueillir_le_clavier();
        self.au_clavier(|app, clavier| {
            if clavier.systeme.is_none() {
                return;
            }
            let Some((cible, texte, selection)) = app.saisie() else {
                return clavier.rentrer();
            };
            let Some(voulu) = clavier.voulu(&cible, texte, selection) else {
                return;
            };
            let attend = matches!(cible, Cible::Champ(_))
                && (app.ui.question.as_ref()).is_some_and(|(q, _)| q.clavier_au_toucher);
            if clavier.tient(&cible) {
                // Une liste a pu céder sa place, d'un geste, à une question où il faut écrire.
                clavier.redemande |= !attend && clavier.attend();
                return clavier.rattraper(voulu);
            }
            clavier.ouvrir(cible, voulu, attend);
        });
    }

    /// **Ce qui s'est tapé jusqu'ici entre dans la saisie**, sans rien confier au clavier : avant
    /// qu'elle se ferme, ou qu'un toucher la change.
    pub(crate) fn recueillir_le_clavier(&mut self) {
        self.au_clavier(|app, clavier| {
            let cible = app.saisie().map(|(cible, ..)| cible);
            let Some(cible) = cible.filter(|c| clavier.tient(c)) else {
                return;
            };
            if let Some((base, lu)) = clavier.nouveau() {
                app.refleter(&cible, base, lu);
            }
        });
    }

    /// Le miroir et l'application, chacun à part : la saisie change pendant qu'on le lit.
    fn au_clavier(&mut self, f: impl FnOnce(&mut Self, &mut Miroir)) {
        let mut clavier = std::mem::take(&mut self.lancement.clavier);
        f(self, &mut clavier);
        clavier.redemande |= self.lancement.clavier.redemande;
        self.lancement.clavier = clavier;
    }

    /// La saisie en cours, s'il y en a une : le champ d'une question d'abord.
    fn saisie(&self) -> Option<(Cible, &str, Selection)> {
        if let Some((q, _)) = &self.ui.question {
            if let Some(c) = &q.champ {
                let genre = q.chiffres.map_or(Genre::Ligne, |_| Genre::Nombre);
                return Some((Cible::Champ(genre), &c.texte, c.selection));
            }
        }
        if let Some((quoi, texte, selection)) = self.champ_tape() {
            return Some((Cible::Frappe(quoi), texte, selection));
        }
        let s = self.editing_session.as_ref()?;
        Some((Cible::Noeud(s.ann_id.clone()), &s.buffer, s.selection))
    }

    /// Où la frappe s'écrit : un Mac y lit `Option` et `Cmd` autrement (MAC-1).
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn on_ecrit(&self) -> crate::app::touches::mac::OnEcrit {
        use crate::app::touches::mac::OnEcrit;
        match self.saisie() {
            None => OnEcrit::Rien,
            Some((Cible::Noeud(_), ..)) => OnEcrit::Texte,
            Some(_) => OnEcrit::Champ,
        }
    }

    /// Ce que le clavier a écrit devient la saisie : dans un nœud, une commande d'écriture,
    /// puis sa sélection ; dans un champ, son texte — un nom ne s'annule pas mot par mot —, ou les
    /// touches qui l'écrivent. Ce qui ne vient pas de ce qu'on lui a confié ne change rien (CLAVIER-5).
    fn refleter(&mut self, cible: &Cible, base: &mut Base, lu: EtatDuClavier) {
        let lue = base.confie.lire(&base.texte, &base.etat, &lu);
        let compose = (lu.composition).map(|(de, a)| de.min(a));
        let du_mot = |lu: &str, r: &Reecriture| {
            compose.is_some_and(|c| {
                base.confie.fenetre.debut() + utf16_vers_utf8(lu, c) < r.plage.start
            })
        };
        let en_mot = lue.as_ref().is_some_and(|r| du_mot(&lu.texte, r));
        base.etat = lu;
        let Some(r) = lue else {
            self.ui.show_toast_a_lire(REFUS);
            return;
        };
        let Some((_, texte, selection)) = self.saisie() else {
            return;
        };
        let portee = r.portee(
            en_mot,
            (&base.texte, base.confie.selection),
            (texte, selection),
        );
        base.texte.replace_range(r.plage, &r.ecrit);
        base.confie.selection = r.selection;
        match cible {
            Cible::Noeud(_) => self.ecrire_dans_le_noeud(portee),
            Cible::Champ(_) => {
                self.retoucher_la_question(|champ| ecrire_dans_le_champ(champ, portee));
            }
            Cible::Frappe(Frappe::Discussion) => {
                ecrire_dans_le_champ(&mut self.dock_manager.discussion.entree, portee);
            }
            Cible::Frappe(_) => self.taper_la_reecriture(&portee),
        }
        self.sonder();
        if matches!(cible, Cible::Noeud(_)) {
            self.garder_la_ligne_en_vue();
        }
    }

    fn ecrire_dans_le_noeud(&mut self, r: Reecriture) {
        let Some(session) = self.editing_session.as_mut() else {
            return;
        };
        let ecrit = !r.plage.is_empty() || !r.ecrit.is_empty();
        if ecrit {
            let remplacee = Selection {
                anchor: r.plage.start,
                head: r.plage.end,
            };
            // Il écrit au curseur, ou efface juste avant : la frappe continue. Plus loin, c'est une correction, à part.
            if session.selection == Selection::at(r.plage.end) {
                (self.historique_du_texte).deplacer_avec(session.selection, remplacee);
            }
            session.selection = remplacee;
            let commande = if r.ecrit.is_empty() {
                Command::Delete(Motion::Char, Direction::Backward)
            } else {
                Command::Insert(r.ecrit)
            };
            self.apply_text_command(commande, false);
        }
        if let Some(session) = self.editing_session.as_mut() {
            if ecrit {
                (self.historique_du_texte).deplacer_avec(session.selection, r.selection);
            }
            session.selection = r.selection;
            session.goal_x = None;
        }
    }
}

fn ecrire_dans_le_champ(champ: &mut Champ, r: Reecriture) {
    champ.texte.replace_range(r.plage, &r.ecrit);
    champ.selection = r.selection;
}

/// **La plus petite réécriture** qui mène de `avant` à `apres` : la plage d'`avant` à remplacer,
/// et ce qui la remplace — tout ce qui précède et suit en commun reste. Les deux bords tombent
/// sur des caractères entiers.
pub fn epissure<'a>(avant: &str, apres: &'a str) -> (Range<usize>, &'a str) {
    let debut = avant
        .char_indices()
        .zip(apres.chars())
        .find(|((_, a), b)| a != b)
        .map_or(avant.len().min(apres.len()), |((i, _), _)| i);
    // La fin commune ne mord pas sur le début commun : « aa » → « aaa » ajoute à la fin.
    let place = avant.len().min(apres.len()) - debut;
    let mut fin = 0;
    for (a, b) in avant.chars().rev().zip(apres.chars().rev()) {
        if a != b || fin + a.len_utf8() > place {
            break;
        }
        fin += a.len_utf8();
    }
    (debut..avant.len() - fin, &apres[debut..apres.len() - fin])
}

/// L'octet UTF-8 d'une position en unités UTF-16. Une position au milieu d'une paire (un
/// emoji) tombe au début du caractère ; au-delà du texte, à sa fin.
pub fn utf16_vers_utf8(texte: &str, position: usize) -> usize {
    let mut unites = 0;
    for (octet, c) in texte.char_indices() {
        unites += c.len_utf16();
        if unites > position {
            return octet;
        }
    }
    texte.len()
}

/// La position en unités UTF-16 d'un octet UTF-8, posé sur un caractère entier.
pub fn utf8_vers_utf16(texte: &str, octet: usize) -> usize {
    texte
        .get(..octet.min(texte.len()))
        .map_or(0, |debut| debut.encode_utf16().count())
}

#[cfg(test)]
mod tests;
