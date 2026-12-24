//! **Ce qu'un dépôt dit**, en une phrase pour tout le lot.

use crate::app::GlucoseApp;
use crate::plateforme::moisson::Moisson;

impl GlucoseApp {
    /// **Le seul message d'un dépôt**, quel qu'il soit : posé, raté, ou remplacé ; et d'un départ qui
    /// change un fichier.
    pub(crate) fn dire_le_depot(&mut self, message: String) {
        self.ui.show_toast(message);
    }

    /// **Un dépôt dont une part n'est pas là** : son message reste jusqu'au geste suivant. Un partage au téléphone ramène
    /// Glucose à l'écran ; en deux secondes, le nom du fichier refusé passait avant d'être lu.
    pub(super) fn dire_ce_qui_manque(&mut self, message: String) {
        self.ui.show_toast_a_lire(message);
    }
}

/// Ce qu'un lot déposé a donné, en une phrase.
///
/// Pure, donc testable sans fenêtre : la formulation d'un message est exactement le genre
/// de chose qui se casse sans qu'aucun test ne le voie.
pub(super) fn compte_rendu(poses: usize, rates: usize) -> String {
    let pluriel = if poses > 1 { "s" } else { "" };
    match (poses, rates) {
        (0, 0) => String::new(),
        (0, 1) => "Le fichier n'a pas pu être posé".to_string(),
        (0, n) => format!("Aucun des {n} fichiers n'a pu être posé"),
        (p, 0) => format!("{p} élément{pluriel} posé{pluriel}"),
        (p, n) => format!(
            "{p} élément{pluriel} posé{pluriel}, {n} illisible{}",
            if n > 1 { "s" } else { "" }
        ),
    }
}

/// **Ce que dit un lien devenu plusieurs images** : combien sont posées, combien manquent, et ce que la livraison ajoute.
pub(crate) fn rendu_d_un_ensemble(poses: usize, moisson: &Moisson) -> String {
    let manquent = moisson.recus.len() + moisson.illisibles - poses;
    avec_les_remarques(compte_rendu(poses, manquent), moisson.remarque.as_slice())
}

/// **Ce que dit un dépôt qui s'est replié** (DEPOT-WEB-6) : un lien posé à la place d'une image
/// est un échec, et le dire « posé » le faisait passer pour une réussite. Le message nomme le
/// site et la raison, et le geste qui rattrape.
pub(super) fn avec_l_echec(rendu: String, echec: Option<&str>, des_liens: bool) -> String {
    match echec {
        None => rendu,
        Some(raison) if des_liens => format!(
            "Image introuvable ({raison}) : lien posé à sa place — clic droit, « Remplacer par l'image »"
        ),
        Some(raison) => format!("{rendu} — l'image entière est introuvable ({raison})"),
    }
}

/// **Ce que les fichiers posés ont à dire d'eux** (🐞 221) : la première remarque en entier, les autres comptées — un dossier
/// de vieux scripts ne fait pas un message de vingt lignes.
pub(super) fn avec_les_remarques(rendu: String, remarques: &[String]) -> String {
    match remarques {
        [] => rendu,
        [seule] => format!("{rendu} — {seule}"),
        [premiere, autres @ ..] => format!("{rendu} — {premiere} (+ {})", autres.len()),
    }
}
