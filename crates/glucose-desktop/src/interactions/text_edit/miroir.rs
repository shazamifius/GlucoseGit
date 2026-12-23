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
//! # L'état qui revient d'avant (CLAVIER-2)
//!
//! Écrire au clavier n'est pas fait quand l'appel rend la main : la demande part dans la file
//! du fil de l'interface d'Android. Relire juste après rend **l'ancien** état, qu'un miroir naïf
//! prendrait pour une réécriture — et il défairait ce que Glucose vient d'écrire. Le miroir
//! retient donc ce que le clavier tenait avant l'envoi, et l'ignore tant qu'il revient.
//!
//! # Jamais le texte entier (CLAVIER-4)
//!
//! Le tampon d'Android est borné : le clavier ne tient que les alentours du curseur
//! ([`fenetre`]), et chaque état lu se comprend dans la fenêtre où il a été écrit.

mod champs;
mod fenetre;

use super::keys::Command;
use crate::app::GlucoseApp;
use crate::plateforme::clavier::{Clavier, EtatDuClavier, Genre};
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
    Champ,
    Frappe(Frappe),
}

impl Cible {
    fn genre(&self) -> Genre {
        match self {
            Cible::Noeud(_) => Genre::Texte,
            Cible::Champ => Genre::Ligne,
            Cible::Frappe(f) => f.genre(),
        }
    }
}

/// Ce que le clavier tient pour une saisie.
struct Accord {
    cible: Cible,
    /// Ce qu'il tient, ou tiendra quand la file l'aura servi.
    tient: EtatDuClavier,
    /// La partie de la saisie que c'est (CLAVIER-4).
    confie: Confie,
    /// Ce qu'il tenait avant le dernier envoi, tant qu'il peut encore le rendre (CLAVIER-2), et ce
    /// que c'était de cette saisie ; rien si c'en était une autre.
    perime: Option<(EtatDuClavier, Option<Confie>)>,
}

/// Ce que le clavier a pu réécrire : ce qu'il tient, puis ce qu'il tenait avant — une lettre a pu
/// partir pendant que la fenêtre bougeait.
type Avant = [Option<(EtatDuClavier, Confie)>; 2];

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

    fn lire(&self) -> EtatDuClavier {
        self.systeme.as_ref().map(|c| c.lire()).unwrap_or_default()
    }

    /// Une saisie neuve : le clavier la tient, et sort sur elle — sauf s'il attend qu'on touche
    /// le champ (RECENTS-2) : le toucher le redemande.
    fn ouvrir(&mut self, cible: Cible, confie: Confie, etat: EtatDuClavier, sortir: bool) {
        let avant = self.lire();
        if let Some(c) = self.systeme.as_ref().filter(|_| sortir) {
            c.montrer(&etat, cible.genre());
        }
        let perime = (!avant.meme_saisie(&etat)).then_some((avant, None));
        self.accord = Some(Accord {
            cible,
            tient: etat,
            confie,
            perime,
        });
        self.redemande = false;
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

    /// **Le clavier a-t-il réécrit la saisie ?** Un état qui revient d'avant l'envoi n'est pas
    /// une réécriture (CLAVIER-2) ; le premier qui en diffère prouve que la file est servie. Rend
    /// ce qu'il tenait avant.
    fn nouveau(&mut self, lu: &EtatDuClavier) -> Option<Avant> {
        let accord = self.accord.as_mut()?;
        if (accord.perime.as_ref()).is_some_and(|(p, _)| p.meme_saisie(lu)) {
            return None;
        }
        let perime = accord.perime.take();
        if accord.tient.meme_saisie(lu) {
            accord.tient.composition = lu.composition;
            return None;
        }
        let tenait = std::mem::replace(&mut accord.tient, lu.clone());
        let perime = match perime {
            // La frappe qui finissait dans la saisie d'avant n'est pas pour celle-ci.
            Some((p, None)) if !p.texte.is_empty() && plus_pres(&p, &tenait, lu) => {
                return Some([None, None]);
            }
            Some((p, Some(confie))) => Some((p, confie)),
            _ => None,
        };
        Some([Some((tenait, accord.confie)), perime])
    }

    /// Ce que Glucose a changé lui-même repart au clavier — et le clavier ressort si on l'a
    /// redemandé.
    fn rattraper(&mut self, confie: Confie, voulu: EtatDuClavier) {
        let Some(accord) = &mut self.accord else {
            return;
        };
        let Some(clavier) = &self.systeme else {
            return;
        };
        if !accord.tient.meme_saisie(&voulu) {
            // S'il revient encore d'avant un envoi, c'est toujours cet état-là qui peut revenir.
            if accord.perime.is_none() {
                accord.perime = Some((accord.tient.clone(), Some(accord.confie)));
            }
            clavier.ecrire(&voulu);
            accord.tient = voulu;
        }
        accord.confie = confie;
        if std::mem::take(&mut self.redemande) {
            clavier.montrer(&accord.tient, accord.cible.genre());
        }
    }
}

impl GlucoseApp {
    /// **Un tour du miroir** : à chaque fois que la boucle a vidé ses évènements.
    pub fn suivre_le_clavier(&mut self) {
        if self.lancement.clavier.systeme.is_none() {
            return;
        }
        let Some((cible, confie, etat)) = self.saisie_au_clavier() else {
            self.lancement.clavier.rentrer();
            return;
        };
        let accord = self.lancement.clavier.accord.as_ref();
        if accord.is_none_or(|a| a.cible != cible) {
            let attend = cible == Cible::Champ
                && (self.ui.question.as_ref()).is_some_and(|(q, _)| q.clavier_au_toucher);
            self.lancement.clavier.ouvrir(cible, confie, etat, !attend);
            return;
        }
        let lu = self.lancement.clavier.lire();
        if let Some(avant) = self.lancement.clavier.nouveau(&lu) {
            self.refleter(&cible, &avant, &lu);
        }
        if let Some((_, confie, voulu)) = self.saisie_au_clavier() {
            self.lancement.clavier.rattraper(confie, voulu);
        }
    }

    /// La saisie en cours, s'il y en a une : le champ d'une question d'abord.
    fn saisie(&self) -> Option<(Cible, &str, Selection)> {
        let champ = (self.ui.question.as_ref()).and_then(|(q, _)| q.champ.as_ref());
        if let Some(c) = champ {
            return Some((Cible::Champ, &c.texte, c.selection));
        }
        if let Some((quoi, texte, selection)) = self.champ_tape() {
            return Some((Cible::Frappe(quoi), texte, selection));
        }
        let s = self.editing_session.as_ref()?;
        Some((Cible::Noeud(s.ann_id.clone()), &s.buffer, s.selection))
    }

    /// Ce que le clavier doit en tenir : sa fenêtre ne change que si le curseur en sort.
    fn saisie_au_clavier(&self) -> Option<(Cible, Confie, EtatDuClavier)> {
        let (cible, texte, selection) = self.saisie()?;
        let fenetre = (self.lancement.clavier.accord.as_ref())
            .filter(|a| a.cible == cible)
            .map(|a| a.confie.fenetre)
            .filter(|f| f.convient(texte, selection))
            .unwrap_or_else(|| Fenetre::autour(texte, selection));
        let etat = fenetre.etat(texte, selection)?;
        Some((cible, Confie { fenetre, selection }, etat))
    }

    /// Ce que le clavier a écrit devient la saisie : dans un nœud, une commande d'écriture,
    /// puis sa sélection ; dans un champ, son texte — un nom ne s'annule pas mot par mot —, ou les
    /// touches qui l'écrivent. Ce qui ne vient pas de ce qu'on lui a confié ne change rien (CLAVIER-5).
    fn refleter(&mut self, cible: &Cible, avant: &Avant, lu: &EtatDuClavier) {
        let lire = |texte: &str| {
            (avant.iter().flatten()).find_map(|(tenait, confie)| {
                let r = confie.lire(texte, tenait, lu)?;
                let selection = r.selection;
                Some((
                    r,
                    Confie {
                        selection,
                        ..*confie
                    },
                ))
            })
        };
        let lue = self.saisie().and_then(|(_, texte, _)| lire(texte));
        let confie = lue.map(|(r, confie)| {
            match cible {
                Cible::Noeud(_) => self.ecrire_dans_le_noeud(r),
                Cible::Champ => {
                    let champ = (self.ui.question.as_mut()).and_then(|(q, _)| q.champ.as_mut());
                    ecrire_dans_le_champ(champ, r);
                }
                Cible::Frappe(Frappe::Discussion) => {
                    ecrire_dans_le_champ(Some(&mut self.dock_manager.discussion.entree), r);
                }
                Cible::Frappe(_) => self.taper_la_reecriture(&r),
            }
            confie
        });
        let Some(confie) = confie else {
            let texte = self.saisie().map_or("", |(_, texte, _)| texte);
            let illisible = (avant[0].as_ref()).is_some_and(|(t, c)| c.tient_encore(texte, t));
            if illisible {
                self.ui.show_toast_a_lire(REFUS);
            }
            return;
        };
        if let Some(accord) = &mut self.lancement.clavier.accord {
            accord.confie = confie;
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
        if !r.plage.is_empty() || !r.ecrit.is_empty() {
            session.selection = Selection {
                anchor: r.plage.start,
                head: r.plage.end,
            };
            let commande = if r.ecrit.is_empty() {
                Command::Delete(Motion::Char, Direction::Backward)
            } else {
                Command::Insert(r.ecrit)
            };
            self.apply_text_command(commande, false);
        }
        if let Some(session) = self.editing_session.as_mut() {
            session.selection = r.selection;
            session.goal_x = None;
        }
    }
}

fn ecrire_dans_le_champ(champ: Option<&mut Champ>, r: Reecriture) {
    if let Some(champ) = champ {
        champ.texte.replace_range(r.plage, &r.ecrit);
        champ.selection = r.selection;
    }
}

/// Cet état vient-il plutôt de `a` que de `b` ?
fn plus_pres(a: &EtatDuClavier, b: &EtatDuClavier, lu: &EtatDuClavier) -> bool {
    if b.selection == (0, utf8_vers_utf16(&b.texte, b.texte.len())) {
        return false; // Tout y est sélectionné : une lettre le remplace, et ne lui ressemble plus.
    }
    let ecart = |de: &EtatDuClavier| {
        let (plage, ecrit) = epissure(&de.texte, &lu.texte);
        plage.len() + ecrit.len()
    };
    ecart(a) < ecart(b)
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
