//! **Les rails d'une page de résultats** (fiche 270) : pour chaque rangée montrée, ses membranes, la
//! couleur de chacune, et le nom de celles qui commencent là.
//!
//! **Un nom n'est pas une rangée** : il tient au rail de la rangée qu'il annonce. Le clavier, la
//! souris, le compte des résultats ne connaissent que les rangées ; rien n'a à sauter un nom.
//!
//! **La page garde sa hauteur** : la place des noms se prend sur le nombre de rangées ([`page`]),
//! sinon la dernière sortirait de l'écran.

use crate::app::GlucoseApp;
use crate::dock::arbre::paint::SANS_TITRE;
use crate::ui::question::{places_de, rangees_qui_tiennent, Precision, Rail, Reponse};
use glucose_core::recherche::{la_membrane, Trouve};
use glucose_core::text::plain_text;

/// Le titre de ce qui ne répond qu'à peu près (PROCHE-2). Il ne reproche rien : la différence est aussi souvent dans la note.
const A_PEU_PRES: &str = "À peu près";

/// `a` est-il dans la membrane de `b` à cette profondeur ? Un trait ne passe pas d'un groupe à l'autre.
fn meme(a: Option<&Trouve>, b: &Trouve, k: usize) -> bool {
    a.is_some_and(|a| {
        a.a_peu_pres() == b.a_peu_pres()
            && a.tableau == b.tableau
            && a.membranes.get(k) == b.membranes.get(k)
    })
}

/// **« À peu près » s'écrit-il au-dessus de `t` ?** Là où le groupe commence, et en haut d'une page qui commence dedans.
fn ouvre_le_groupe(avant: Option<&Trouve>, t: &Trouve) -> bool {
    t.a_peu_pres() && !avant.is_some_and(Trouve::a_peu_pres)
}

/// **Cette membrane de `t` écrit-elle son nom au-dessus de lui ?** Là où elle commence — sauf si `t`
/// est la membrane elle-même : sa rangée la dit déjà.
fn se_nomme(avant: Option<&Trouve>, t: &Trouve, k: usize) -> bool {
    !meme(avant, t, k) && t.membranes.get(k) != t.id.as_ref()
}

/// **Combien de résultats tiennent dans une page** qui commence à celui-ci : ses `places` sans
/// membrane, un peu moins quand des noms s'écrivent.
pub(crate) fn page(trouves: &[Trouve], debut: usize, places: usize) -> usize {
    let noms = (debut..trouves.len()).map(|i| {
        let avant = (i > debut).then(|| &trouves[i - 1]);
        combien_de_noms(avant, &trouves[i])
    });
    rangees_qui_tiennent(noms, places)
}

/// Les lignes écrites au-dessus de `t` : les noms de ses membranes, et le titre de son groupe.
fn combien_de_noms(avant: Option<&Trouve>, t: &Trouve) -> usize {
    (0..t.membranes.len())
        .filter(|&k| se_nomme(avant, t, k))
        .count()
        + usize::from(ouvre_le_groupe(avant, t))
}

/// **Les places de la plus haute rangée** : celle qui ouvre une page redit le nom de toutes ses membranes.
pub(crate) fn la_plus_haute(trouves: &[Trouve]) -> usize {
    let noms = trouves.iter().map(|t| combien_de_noms(None, t)).max();
    places_de(noms.unwrap_or(0))
}

const HORS_DES_MEMBRANES: &str = "Hors des membranes";

/// Celui d'avant était dans une membrane, celui-ci n'est dans aucune.
fn sort_des_membranes(trouves: &[Trouve], i: usize) -> bool {
    trouves[i].membranes.is_empty() && !trouves[i - 1].membranes.is_empty()
}

/// Le nom d'une membrane, en texte simple ; sans titre, ce qu'en dit l'arbre des membranes.
fn nom_de(titre: Option<String>) -> String {
    titre
        .map(|t| plain_text(&t).trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| SANS_TITRE.to_string())
}

impl GlucoseApp {
    /// **Pose les rails de la page** qui commence à `debut` : un rail commence là où la rangée
    /// d'avant n'est pas dans la même membrane, et finit là où celle d'après n'y est plus.
    pub(crate) fn poser_les_rails(
        &self,
        trouves: &[Trouve],
        (debut, fin): (usize, usize),
        nommer: bool,
        precisions: &mut [(Reponse, Precision)],
    ) {
        for (reponse, precision) in precisions.iter_mut() {
            let Reponse::Choix(i) = *reponse else {
                continue;
            };
            let Some(t) = trouves.get(i) else { continue };
            // Hors de la page, le voisin n'est pas montré : le rail s'arrête à son bord, et la page
            // qui commence au milieu d'une membrane redit son nom.
            let avant = (i > debut).then(|| &trouves[i - 1]);
            let apres = trouves.get(i + 1).filter(|_| i + 1 < fin);
            precision.rails = (0..t.membranes.len())
                .map(|k| self.rail(t, k, (avant, apres)))
                .collect();
            if nommer {
                precision.groupe = ouvre_le_groupe(avant, t).then(|| A_PEU_PRES.to_string());
                continue;
            }
            precision.rails.iter_mut().for_each(|r| r.nom = None);
            // Sans la place d'un titre, chaque rangée le dit d'elle-même.
            if t.a_peu_pres() {
                precision.texte = format!("{}, {}", A_PEU_PRES.to_lowercase(), precision.texte);
            }
        }
        if self.ui.neuve.is_some() {
            // L'interface neuve n'a pas de traits : le nom de la membrane la plus proche, une fois, en petit titre.
            for (reponse, precision) in precisions.iter_mut() {
                let Reponse::Choix(i) = *reponse else {
                    continue;
                };
                let titre = precision.rails.iter().rev().find_map(|r| r.nom.clone());
                // Sans ce mot, une phrase qui n'est dans aucune aurait l'air d'être dans la précédente.
                let dehors = nommer && i > debut && sort_des_membranes(trouves, i);
                let titre = titre.or_else(|| dehors.then(|| HORS_DES_MEMBRANES.to_string()));
                precision.rails = titre.map(Rail::titre).into_iter().collect();
            }
            return;
        }
        // Toutes les rangées réservent la même largeur : les phrases s'alignent d'une rangée à l'autre.
        let profondeur = (precisions.iter())
            .map(|(_, p)| p.rails.len())
            .max()
            .unwrap_or(0);
        for (_, precision) in precisions.iter_mut() {
            precision.rails.resize(profondeur, Rail::vide());
        }
    }

    /// Le rail de cette membrane de `t`, entre la rangée d'avant et celle d'après.
    fn rail(
        &self,
        t: &Trouve,
        k: usize,
        (avant, apres): (Option<&Trouve>, Option<&Trouve>),
    ) -> Rail {
        let (propre, titre) = la_membrane(&self.vu().project, &t.tableau, &t.membranes[k]);
        let gris = self.renderer.theme.text_muted.to_color_u8();
        let couleur = propre
            .as_deref()
            .and_then(crate::renderer::parse_hex_rgb)
            .unwrap_or((gris.red(), gris.green(), gris.blue()));
        Rail {
            couleur,
            commence: !meme(avant, t, k),
            finit: !meme(apres, t, k),
            vide: false,
            nom: se_nomme(avant, t, k).then(|| nom_de(titre)),
        }
    }
}

#[cfg(test)]
mod tests;
