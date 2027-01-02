//! **La question, placée** : au centre de l'écran, à la largeur qu'il laisse.
//!
//! # LIRE-1 — ce qui ne tient pas se lit et se touche quand même
//!
//! Les réponses restent à l'écran (POPUP-1), et le texte prend ce qu'elles laissent. Sur un téléphone, il n'en restait
//! rien : « ce qu'elle lit part chez meta.ai » disparaissait, et « Autoriser » restait (fiche 568). Pour toutes les
//! questions : couché, le texte passe à gauche des réponses ; coupé, il le dit, et le toucher montre la suite ; trop
//! nombreuses, les réponses se tournent par pages ([`super::fenetre`]) ; et ce qui engage attend qu'on ait tout lu
//! ([`super::lecture`]).

use super::fenetre::{montrees, Montree};
use super::{boutons, champ, pastilles, retenue, Placee, Question, Rangee, Reponse};
use super::{BOUTON, CORPS, INTERLIGNE, LARGEUR_MAX, MARGE_ECRAN, PAD, TITRE};
use crate::typography::{Face, Typography};
use crate::ui::mise_en_lignes::{lignes, superposer};

/// Elle descend sous la barre du système, jusqu'au bord de la vitre : ses coins du bas ne se voient pas.
const SOUS_UNE_FEUILLE: f32 = 96.0;
const LA_SUITE: &str = "… touche pour lire la suite";
const LE_DEBUT: &str = "↑ touche pour relire le début";
/// Sous cette hauteur, un écran plus large que haut est un téléphone couché : la limite d'Android (hauteur « compacte »).
const COUCHE: f32 = 480.0;
/// Ce que les réponses laissent toujours au texte : deux lignes, et celle qui dit qu'il continue.
const LIGNES_AU_MOINS: usize = 3;

/// Ce que la question demande, et ce que l'écran lui laisse.
struct Mesures {
    /// Le texte à gauche, les réponses à droite.
    couchee: bool,
    feuille: bool,
    marge: f32,
    largeur: f32,
    /// La largeur du texte, ses marges comprises.
    colonne: f32,
    titre: Vec<String>,
    texte: Vec<String>,
    /// Les lignes du texte qui ont leur place.
    tiennent: usize,
    entre: f32,
    des_pastilles: f32,
    /// Le champ et les pastilles.
    du_champ: f32,
    montrees: Vec<Montree>,
    des_reponses: f32,
    /// La hauteur que l'écran laisse aux réponses.
    aux_reponses: f32,
}

impl Mesures {
    fn de(
        q: &Question,
        titre: &str,
        typo: &Typography,
        (w, h): (f32, f32),
        s: f32,
        couchee: bool,
    ) -> Self {
        // Une liste qui situe ses réponses s'élargit : un nom à gauche, sa précision à droite.
        let max = match (couchee, q.precisions.is_empty()) {
            (true, _) => 2.0 * LARGEUR_MAX,
            (false, true) => LARGEUR_MAX,
            (false, false) => boutons::LARGEUR_LISTE,
        };
        let feuille = q.feuille.filter(|_| !couchee);
        let largeur = match feuille {
            Some(_) => w,
            None => (w - 2.0 * MARGE_ECRAN * s).min(max * s).max(1.0),
        };
        let colonne = if couchee { largeur / 2.0 } else { largeur };
        let interieur = (colonne - 2.0 * PAD * s).max(1.0);
        let titre = lignes(typo, titre, (TITRE * s, Face::Bold), interieur);
        let texte = lignes(typo, &q.texte, (CORPS * s, Face::Regular), interieur);
        let entre = if titre.is_empty() { 0.0 } else { PAD * s / 2.0 };
        // Le champ prend la hauteur d'une réponse : la cible d'un doigt.
        let rangee = |la: bool| if la { BOUTON * s } else { 0.0 };
        let des_pastilles = rangee(q.pastilles.is_some());
        let du_champ = rangee(q.champ.is_some()) + des_pastilles;
        let pas = CORPS * s * INTERLIGNE;
        let fixe = PAD * s * 2.0 + titre.len() as f32 * TITRE * s * INTERLIGNE + entre + du_champ;
        // Sur un écran minuscule, la marge cède la première.
        let libre = h - fixe.max(3.0 * BOUTON * s);
        let (marge, place) = if let Some(haut) = feuille {
            // Sur un écran minuscule, la bande cède la première.
            let marge = haut.min(libre.max(0.0));
            (marge, h - marge)
        } else {
            let marge = (libre / 2.0).clamp(0.0, MARGE_ECRAN * s);
            (marge, h - 2.0 * marge)
        };
        let au_moins = texte.len().min(LIGNES_AU_MOINS) as f32 * pas;
        let aux_reponses = if couchee {
            place
        } else {
            place - fixe - au_moins
        };
        let hauteur = |rang| boutons::hauteur_de(q, rang, CORPS * s, s);
        let montrees = montrees(q, aux_reponses, s, hauteur);
        let prise = |m: &Montree| match m {
            Montree::Choix(rang) => hauteur(*rang),
            _ => BOUTON * s,
        };
        let des_reponses = montrees.iter().map(prise).sum();
        let dessous = if couchee { 0.0 } else { des_reponses };
        Self {
            couchee,
            feuille: feuille.is_some(),
            marge,
            largeur,
            colonne,
            titre,
            texte,
            tiennent: ((place - fixe - dessous) / pas).floor().max(0.0) as usize,
            entre,
            des_pastilles,
            du_champ,
            montrees,
            des_reponses,
            aux_reponses,
        }
    }

    /// Tout ne tient pas, l'un sous l'autre. Les rangées ne se comptent pas : « 1 plus haut » prend la place de la réponse
    /// qu'il cache, et le compte tombe juste.
    fn a_l_etroit(&self) -> bool {
        let cachees = |m: &Montree| matches!(m, Montree::Aller(..));
        self.texte.len() > self.tiennent || self.montrees.iter().any(cachees)
    }

    /// **Les lignes à montrer** après `lues` signes, et d'où reprendre si on les touche. Un texte trop long se coupe à
    /// ce que l'écran laisse, et le dit.
    fn page(&mut self, lues: usize) -> Option<usize> {
        if self.texte.len() <= self.tiennent {
            return None;
        }
        // Une seule ligne ne dirait que « la suite ».
        if self.tiennent < 2 {
            self.texte.truncate(self.tiennent);
            self.texte.iter_mut().for_each(|l| *l = "…".into());
            return None;
        }
        let mut avant = vec![0];
        for ligne in &self.texte {
            let signes = ligne.chars().filter(|c| !c.is_whitespace()).count();
            avant.push(avant[avant.len() - 1] + signes);
        }
        let total = self.texte.len();
        // La dernière ligne qui commence là, ou avant : une ligne recoupée se relit, aucune ne se saute.
        let commence = avant[..total].partition_point(|signes| *signes <= lues);
        let debut = if lues < avant[total] { commence - 1 } else { 0 };
        let fin = (debut + self.tiennent - 1).min(total);
        self.texte.truncate(fin);
        self.texte.drain(..debut);
        let encore = fin < total;
        self.texte
            .push(if encore { LA_SUITE } else { LE_DEBUT }.into());
        Some(if encore { avant[fin] } else { 0 })
    }
}

/// Un téléphone couché : le texte peut passer à gauche des réponses.
fn se_couche((w, h): (f32, f32), s: f32) -> bool {
    w > h && h < COUCHE * s
}

/// **Combien de réponses d'une ligne tiennent à l'écran** sous ce que cette question dit, titrée ainsi.
pub fn tiennent(
    q: &Question,
    titre: &str,
    typo: &Typography,
    ecran: (f32, f32),
    scale: f32,
) -> usize {
    let s = crate::theme::clamp_ui_scale(scale);
    let m = Mesures::de(q, titre, typo, ecran, s, se_couche(ecran, s));
    (m.aux_reponses / (BOUTON * s)).floor().max(1.0) as usize
}

/// **Place la question** au centre de l'écran, à la largeur que l'écran laisse.
pub fn placer(q: &Question, typo: &Typography, (w, h): (f32, f32), scale: f32) -> Placee {
    let s = crate::theme::clamp_ui_scale(scale);
    let mut m = Mesures::de(q, &q.titre, typo, (w, h), s, false);
    if se_couche((w, h), s) && m.a_l_etroit() {
        m = Mesures::de(q, &q.titre, typo, (w, h), s, true);
    }
    let (corps_titre, corps_texte) = (TITRE * s, CORPS * s);
    let (pas_titre, pas_texte) = (corps_titre * INTERLIGNE, corps_texte * INTERLIGNE);
    let coupe = m.texte.len() > m.tiennent;
    let reprendre = m.page(q.lues);
    let des_lignes = m.texte.len() as f32 * pas_texte;
    let haut_du_texte = m.titre.len() as f32 * pas_titre + m.entre + des_lignes;
    let du_texte = PAD * s * 2.0 + haut_du_texte + m.du_champ;
    let hauteur = match m.couchee {
        true => du_texte.max(m.des_reponses),
        false => du_texte + m.des_reponses,
    };
    let (largeur, x) = (m.largeur, (w - m.largeur) / 2.0);
    let (y, hauteur) = match m.feuille {
        true => (m.marge, h - m.marge + SOUS_UNE_FEUILLE * s),
        false => (((h - hauteur) / 2.0).max(m.marge), hauteur),
    };
    let (titre, apres_le_titre) = superposer(m.titre, y + PAD * s, pas_titre);
    let (texte, _) = superposer(m.texte, apres_le_titre + m.entre, pas_texte);
    let sous_le_texte = y + PAD * s * 1.5 + haut_du_texte;
    let dedans = |haut| (x + PAD * s, haut, m.colonne - 2.0 * PAD * s, BOUTON * s);
    let champ = (q.champ.as_ref()).map(|c| (dedans(sous_le_texte), c.clone()));
    let vide = q.collable && q.champ.as_ref().is_some_and(|c| c.texte.is_empty());
    let coller = vide.then(|| champ::placer_coller(typo, dedans(sous_le_texte), (corps_texte, s)));
    // Sous le champ, ou là où il serait.
    let pastilles = (q.pastilles.as_ref())
        .map(|p| pastilles::placer(p, dedans(sous_le_texte + m.du_champ - m.des_pastilles)));
    let reponses = match m.couchee {
        true => (x + m.colonne, y, largeur - m.colonne),
        false => (x, y + du_texte, largeur),
    };
    let mut placee = Placee {
        carte: (x, y, largeur, hauteur),
        titre,
        texte,
        suite: reprendre.map(|lues| {
            let zone: Rangee = (x, apres_le_titre, m.colonne, m.entre + des_lignes);
            (zone, Reponse::LireLaSuite(lues))
        }),
        cache: coupe && reprendre.is_none(),
        boutons: boutons::placer(q, typo, &m.montrees, reponses, (corps_texte, s)),
        champ,
        coller,
        pastilles,
        focus: (m.montrees.iter())
            .position(|m| *m == Montree::Choix(q.focus) && !q.venue_seule && !q.defilee)
            .unwrap_or(usize::MAX),
        precisions: q.precisions.clone(),
        interrupteurs: q.interrupteurs.clone(),
        retenue: q.retenue.as_ref().map(retenue::Retenue::maintenant),
        eteintes: q.eteintes.clone(),
        corps: (corps_titre, corps_texte),
        gauche: x + PAD * s,
    };
    if !q.lu && !placee.montre_la_fin() {
        placee.eteintes.extend(&q.apres_lecture);
    }
    placee
}
