//! **CLAVIER-4 — le clavier ne tient que les alentours du curseur**.
//!
//! `GameTextInput` recopie ce qu'on lui confie dans un tampon de 65 536 octets
//! (`DEFAULT_MAX_STRING_SIZE`). Au-delà il coupe, garde la longueur d'avant, et ce qu'on relit est
//! vide : le miroir recopiait ce vide, et tout le texte disparaissait. Aucun clavier ne demande un
//! texte entier : Android lui-même n'en donne que 2 048 caractères à la fois
//! (`EditorInfo.MEMORY_EFFICIENT_TEXT_LENGTH`).
//!
//! La fenêtre se compte **par ce qu'elle laisse dehors**, avant et après : ce que le clavier écrit
//! dedans ne la déplace pas. Elle ne bouge que si le curseur s'approche d'un bord coupé — chaque
//! déplacement interrompt le mot que le clavier compose. D'une sélection plus longue qu'une
//! [`MARGE`], le clavier ne voit que les deux bouts : ce qu'il écrit la remplace en entier.
//!
//! **CLAVIER-5 — un état qui ne vient pas de ce qu'on a confié ne remplace rien** : [`Confie::lire`]
//! le refuse, et le miroir rend au clavier le texte qu'il devait tenir.

use super::{epissure, utf16_vers_utf8, utf8_vers_utf16};
use crate::plateforme::clavier::EtatDuClavier;
use glucose_core::text::Selection;
use std::ops::Range;

/// Ce que le clavier voit au moins de chaque côté du curseur, en octets : 2 048 caractères de deux
/// octets. Une fenêtre en porte au plus sept, qui doublées (le pire de l'UTF-8 de Java) tiennent
/// dans le tampon.
pub(super) const MARGE: usize = 4096;

/// La partie d'un texte confiée au clavier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fenetre {
    /// Les octets laissés avant elle.
    avant: usize,
    /// Les octets laissés après elle.
    apres: usize,
}

/// **Ce qu'on a confié au clavier** : quelle part de la saisie, et sa sélection à ce moment-là —
/// celle de la saisie a pu bouger depuis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Confie {
    pub fenetre: Fenetre,
    pub selection: Selection,
}

/// Ce que le clavier a changé, dit dans la saisie entière.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reecriture {
    pub plage: Range<usize>,
    pub ecrit: String,
    pub selection: Selection,
}

impl Reecriture {
    /// **La même réécriture, dans la saisie d'à présent** : elle part de `base`, que Glucose a pu
    /// changer depuis. Ce que chacun a écrit reste ; ce que l'un des deux a retiré est parti. Au même
    /// endroit, ce que le clavier écrit vient après — sauf s'il continue le mot qu'il compose
    /// (`en_mot`), qui reste d'un seul tenant.
    pub fn portee(
        &self,
        en_mot: bool,
        (base, choisi): (&str, Selection),
        (texte, selection): (&str, Selection),
    ) -> Self {
        let (retire, pose) = epissure(base, texte);
        let change = !retire.is_empty() || !pose.is_empty();
        if !change && selection == choisi {
            return self.clone();
        }
        let ajoute = retire.start + pose.len();
        let (de, a) = (self.plage.start, self.plage.end);
        let entoure = change && de < retire.start && a > retire.end;
        let plage = match () {
            () if !change || (a <= retire.start && (de < retire.start || en_mot)) => de..a,
            () if de >= retire.end => ajoute + de - retire.end..ajoute + a - retire.end,
            () => {
                let debut = if de < retire.start { de } else { ajoute };
                let fin = match a > retire.end {
                    true => ajoute + a - retire.end,
                    false if de < retire.start => retire.start,
                    false => ajoute,
                };
                debut..fin
            }
        };
        let garde = if entoure { pose } else { "" };
        let ecrit = [garde, &self.ecrit].concat();
        let rien = plage.is_empty() && ecrit.is_empty();
        let ou = |o: usize| match o {
            _ if rien || o < plage.start => o,
            _ if o >= plage.end => plage.start + ecrit.len() + o - plage.end,
            _ => plage.start + ecrit.len(),
        };
        Self {
            selection: Selection {
                anchor: ou(selection.anchor),
                head: ou(selection.head),
            },
            plage,
            ecrit,
        }
    }
}

/// Les bornes d'une sélection, dans l'ordre du texte.
fn bornes(s: Selection) -> (usize, usize) {
    (s.anchor.min(s.head), s.anchor.max(s.head))
}

/// Le bord de caractère à cet octet, ou juste avant.
fn bord(texte: &str, octet: usize) -> usize {
    let mut o = octet.min(texte.len());
    while !texte.is_char_boundary(o) {
        o -= 1;
    }
    o
}

/// Un texte confié : deux morceaux qui se touchent quand rien n'a été retiré entre eux.
struct Extrait {
    texte: String,
    /// Où le premier morceau finit, dans l'extrait.
    joint: usize,
    /// Les octets de la sélection retirés à cet endroit.
    retires: usize,
}

impl Fenetre {
    /// Une fenêtre neuve : deux marges de chaque côté de la sélection.
    pub fn autour(texte: &str, selection: Selection) -> Self {
        let (a, b) = bornes(selection);
        Self {
            avant: bord(texte, a.saturating_sub(2 * MARGE)),
            apres: texte.len() - bord(texte, b.saturating_add(2 * MARGE)),
        }
    }

    /// L'octet de la saisie où elle commence.
    pub fn debut(self) -> usize {
        self.avant
    }

    /// Ce qu'elle couvre de ce texte ; rien si le texte n'est plus celui où elle a été prise.
    fn plage(self, texte: &str) -> Option<Range<usize>> {
        let fin = texte.len().checked_sub(self.apres)?;
        let tient =
            self.avant <= fin && texte.is_char_boundary(self.avant) && texte.is_char_boundary(fin);
        tient.then_some(self.avant..fin)
    }

    /// La sélection y a-t-elle encore assez de texte de chaque côté, et pas trop ?
    pub fn convient(self, texte: &str, selection: Selection) -> bool {
        let (a, b) = bornes(selection);
        let cote = |dedans: usize, coupe: bool| dedans <= 3 * MARGE && (!coupe || dedans >= MARGE);
        self.plage(texte).is_some_and(|p| {
            p.start <= a
                && b <= p.end
                && cote(a - p.start, self.avant > 0)
                && cote(p.end - b, self.apres > 0)
        })
    }

    fn extrait(self, texte: &str, selection: Selection) -> Option<Extrait> {
        let p = self.plage(texte)?;
        let (a, b) = bornes(selection);
        let longue = p.start <= a && b <= p.end && b - a > MARGE;
        let (c, d) = match longue {
            true => (bord(texte, a + MARGE / 2), bord(texte, b - MARGE / 2)),
            false => (p.end, p.end),
        };
        Some(Extrait {
            texte: [&texte[p.start..c], &texte[d..p.end]].concat(),
            joint: c - p.start,
            retires: d - c,
        })
    }

    /// Ce qu'une saisie confie au clavier : son texte, et sa sélection en unités UTF-16.
    pub fn etat(self, texte: &str, selection: Selection) -> Option<EtatDuClavier> {
        let e = self.extrait(texte, selection)?;
        let dedans = |octet: usize| {
            let o = octet.saturating_sub(self.avant);
            let o = if o > e.joint { o - e.retires } else { o };
            utf8_vers_utf16(&e.texte, o)
        };
        Some(EtatDuClavier {
            selection: (dedans(selection.anchor), dedans(selection.head)),
            texte: e.texte,
            composition: None,
        })
    }

    /// Un bord coupé est à une marge du curseur au moins : le clavier n'y touche pas.
    fn bords_intacts(self, extrait: &str, lu: &str) -> bool {
        let debut = &extrait[..bord(extrait, MARGE / 2)];
        let fin = &extrait[bord(extrait, extrait.len().saturating_sub(MARGE / 2))..];
        (self.avant == 0 || lu.starts_with(debut)) && (self.apres == 0 || lu.ends_with(fin))
    }
}

impl Confie {
    /// Ces unités UTF-16 du clavier, en octets de la saisie. Rien quand il ne voit que les deux bouts
    /// d'une longue sélection : elle remplace tout mot qu'il composait.
    pub fn dans_la_saisie(self, extrait: &str, unites: Range<usize>) -> Option<Range<usize>> {
        let ou = |u| self.fenetre.avant + utf16_vers_utf8(extrait, u);
        self.d_un_tenant().then(|| ou(unites.start)..ou(unites.end))
    }

    /// Ces octets de la saisie, en unités UTF-16 du clavier, s'il les voit.
    pub fn dans_l_extrait(self, extrait: &str, octets: Range<usize>) -> Option<Range<usize>> {
        let debut = octets.start.checked_sub(self.fenetre.avant)?;
        let fin = octets.end.checked_sub(self.fenetre.avant)?;
        let vu = self.d_un_tenant() && fin <= extrait.len();
        vu.then(|| utf8_vers_utf16(extrait, debut)..utf8_vers_utf16(extrait, fin))
    }

    fn d_un_tenant(self) -> bool {
        let (a, b) = bornes(self.selection);
        b - a <= MARGE
    }

    /// **Un état du clavier, rendu à la saisie entière.** `tenait` est ce que le clavier tenait
    /// avant. Rien si l'un des deux ne vient pas de ce qu'on lui a confié (CLAVIER-5).
    pub fn lire(
        self,
        texte: &str,
        tenait: &EtatDuClavier,
        lu: &EtatDuClavier,
    ) -> Option<Reecriture> {
        let Self { fenetre, selection } = self;
        let e = fenetre.extrait(texte, selection)?;
        let (plage, ecrit) = match e.retires {
            _ if lu.texte == e.texte => (0..0, ""),
            0 => epissure(&e.texte, &lu.texte),
            _ => autour_du_joint(&e, &lu.texte),
        };
        let change = !plage.is_empty() || !ecrit.is_empty();
        if change && !(fenetre.bords_intacts(&e.texte, &lu.texte) && self.voulu(&e, &plage, tenait))
        {
            return None;
        }
        let ou = |unite| {
            let o = utf16_vers_utf8(&lu.texte, unite);
            // Un curseur qui saute au bord coupé allait au bout du texte : début, fin, ou « Tout
            // sélectionner » du clavier. Un pas ordinaire en reste à une marge.
            match o {
                0 if !change && fenetre.avant > 0 => return 0,
                _ if !change && fenetre.apres > 0 && o == lu.texte.len() => return texte.len(),
                _ => {}
            }
            let saute = !change && o > e.joint;
            fenetre.avant + o + if saute { e.retires } else { 0 }
        };
        let fin = plage.end + if change { e.retires } else { 0 };
        Some(Reecriture {
            plage: fenetre.avant + plage.start..fenetre.avant + fin,
            ecrit: ecrit.to_string(),
            selection: Selection {
                anchor: ou(lu.selection.0),
                head: ou(lu.selection.1),
            },
        })
    }

    /// **Toucher à tous les mots, c'est voulu** quand il n'en part pas plus que ce qui était
    /// sélectionné, ou que ce que le clavier composait (une dictée qu'il corrige), ou s'il n'y a
    /// qu'un mot. Sinon, un texte dont il ne reste aucun mot n'est pas le nôtre.
    fn voulu(self, e: &Extrait, plage: &Range<usize>, tenait: &EtatDuClavier) -> bool {
        let (a, b) = bornes(self.selection);
        let part = e.texte[plage.clone()].encode_utf16().count();
        let reste = [&e.texte[..plage.start], &e.texte[plage.end..]];
        (reste.iter()).any(|r| r.contains(char::is_whitespace))
            || plage.len() + e.retires <= b - a
            || (tenait.composition).is_some_and(|(de, a)| part <= a.saturating_sub(de))
            || !e.texte.trim().contains(char::is_whitespace)
    }
}

/// La réécriture d'un extrait dont la sélection a perdu son milieu : elle passe toujours par le
/// joint, sans quoi ce qui a été retiré resterait dans le texte.
fn autour_du_joint<'a>(e: &Extrait, lu: &'a str) -> (Range<usize>, &'a str) {
    let commun = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>| {
        (a.zip(b).take_while(|(x, y)| x == y))
            .map(|(x, _)| x.len_utf8())
            .sum::<usize>()
    };
    let (gauche, droite) = e.texte.split_at(e.joint);
    let debut = commun(&mut gauche.chars(), &mut lu.chars());
    let reste = &lu[debut..];
    let fin = commun(&mut droite.chars().rev(), &mut reste.chars().rev());
    (debut..e.texte.len() - fin, &reste[..reste.len() - fin])
}
