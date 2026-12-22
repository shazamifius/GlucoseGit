//! **🐞 205 — une seconde ouverture rend la main à la première** (fiche 443).
//!
//! Le verrou (🐞 56, fiche 285) empêche deux fenêtres d'écrire un document ; il n'empêchait pas la
//! seconde de s'ouvrir, vide, dans le même dossier. Un travail commencé là devenait un brouillon,
//! et l'enregistrer remplaçait le dernier document : le lancement suivant rouvrait l'autre.
//!
//! Avant toute fenêtre et toute écriture, le lancement cherche donc ce qu'il ouvrirait : le
//! document demandé, sinon un brouillon, sinon le dernier document, sinon une fenêtre vierge. Si un
//! autre Glucose le tient déjà et que sa fenêtre voit qu'on frappe à sa porte
//! ([`super::super::attention`]), il n'y a rien à ouvrir ici.
//!
//! Un brouillon libre se rouvre toujours, et un autre document demandé aussi : deux fenêtres sur
//! deux documents restent permises. Tenu par une fenêtre figée, ou qui finit, le document est
//! demandé quand même : l'ouverture dit alors qu'il est tenu, comme `Ctrl+O`.
//!
//! Deux commandes posent la même question **sans rien ouvrir** ([`rendre_la_main`],
//! [`attendre_son_tour`], fiche 446) : ce qui
//! lance Glucose sait ainsi s'il doit vider son journal (🐞 210), et un service qui le relance
//! attend son tour au lieu de frapper toutes les dix secondes (🐞 209).

use super::super::{attention, verrou};
use super::{ce_qui_attend, souvenir, Interrompu};
use crate::chemins;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Ce qu'un lancement doit faire.
#[derive(Debug, PartialEq, Eq)]
pub enum Lancement {
    /// Ouvrir une fenêtre, sur ce document s'il y en a un de demandé.
    Ouvrir(Option<PathBuf>),
    /// La fenêtre qui tient ce document (ou ce dossier, encore vierge) a vu : finir, sans rien écrire.
    RendreLaMain(PathBuf),
}

/// Ce que ce lancement ouvrirait, et qu'un autre Glucose tient peut-être.
enum Vise {
    /// Un document nommé, tenu par un autre.
    Document(PathBuf),
    /// Du travail sans nom, tenu par un autre — ou rien : la fenêtre vierge tient le dossier.
    SansNom(PathBuf),
}

impl Vise {
    fn chemin(&self) -> &Path {
        match self {
            Self::Document(p) | Self::SansNom(p) => p,
        }
    }
}

/// **Ce que ce lancement ouvrirait et qu'il ne trouverait pas libre**, dans l'ordre même de la
/// reprise (BROUILLON-1) ; `None` : quelque chose l'attend, que personne ne tient.
fn vise(dossier: &Path, demande: Option<&Path>) -> Option<Vise> {
    let tenu = |d: PathBuf| verrou::tenu_ailleurs(&d).then_some(Vise::Document(d));
    if let Some(d) = demande {
        return tenu(d.to_path_buf());
    }
    let brouillons = dossier.join(chemins::BROUILLONS);
    let attentes = ce_qui_attend(&brouillons);
    if matches!(attentes.premier, Some(Interrompu::Brouillon(_))) {
        return None;
    }
    let date = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    if let Some(brouillon) = attentes.tenus.into_iter().max_by_key(date) {
        return Some(Vise::SansNom(brouillon));
    }
    if attentes.premier.is_some() {
        return None;
    }
    let dernier = souvenir(&brouillons).and_then(tenu);
    Some(dernier.unwrap_or(Vise::SansNom(brouillons)))
}

/// **Ce que ce lancement doit faire**, dans ce dossier, sur `demande` s'il y en a un. Une fenêtre
/// qui n'a rien vu après `patience` est figée.
pub fn decider(dossier: &Path, demande: Option<PathBuf>, patience: Duration) -> Lancement {
    let Some(vise) = vise(dossier, demande.as_deref()) else {
        return Lancement::Ouvrir(demande);
    };
    if attention::demander(&dossier.join(chemins::ATTENTION), vise.chemin(), patience) {
        return Lancement::RendreLaMain(vise.chemin().to_path_buf());
    }
    match vise {
        Vise::Document(d) => Lancement::Ouvrir(Some(d)),
        Vise::SansNom(_) => Lancement::Ouvrir(demande),
    }
}

/// **Attend que ce lancement ait quelque chose à ouvrir** (🐞 209) : tant qu'un Glucose tient ce
/// qu'il ouvrirait, il attend que celui-là finisse, sans le déranger. Ni délai, ni guet.
pub fn attendre_son_tour(dossier: &Path, demande: Option<&Path>) {
    let portes = dossier.join(chemins::ATTENTION);
    while vise(dossier, demande).is_some_and(|v| attention::attendre_la_fin(&portes, v.chemin())) {}
}

/// **`glucose --rendre-la-main [document]`** : 0 si la fenêtre déjà ouverte est prévenue, 1 s'il
/// faut ouvrir. N'ouvre rien.
pub fn rendre_la_main(dossier: &Path, demande: Option<PathBuf>) -> i32 {
    match decider(dossier, demande, attention::FIGEE) {
        Lancement::RendreLaMain(tenu) => {
            dire_qu_on_rend_la_main(&tenu);
            0
        }
        Lancement::Ouvrir(_) => 1,
    }
}

/// Le dire là où l'on a lancé Glucose.
pub fn dire_qu_on_rend_la_main(tenu: &Path) {
    crate::dire!(
        "[Glucose] déjà ouvert : sa fenêtre est prévenue, aucune autre ne s'ouvre ({})",
        tenu.display()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::GlucoseApp;
    use crate::epreuve::Dossier;
    use crate::persist::disque::tests::{application, image_suivante, noter};
    use std::collections::BTreeMap;

    /// La patience des épreuves où personne ne répondra.
    const COURTE: Duration = Duration::from_millis(200);

    /// **La prise tient sous le plafond d'un Mac** (104 octets, son zéro final compris), dont le
    /// dossier temporaire en prend 49 : vérifié partout, pour ne pas l'apprendre de sa seule CI.
    fn la_prise_tiendrait_sur_un_mac(d: &Path) {
        let prise = d.join(chemins::ATTENTION).join("0123456789abcdef");
        let sous_le_temporaire = prise.strip_prefix(std::env::temp_dir()).unwrap();
        let longueur = 49 + sous_le_temporaire.as_os_str().len();
        assert!(longueur < 104, "{longueur} octets : {}", prise.display());
    }

    /// Une première fenêtre, son document nommé, tenu, et sa porte ouverte.
    fn premiere(d: &Path) -> (GlucoseApp, PathBuf) {
        la_prise_tiendrait_sur_un_mac(d);
        let chemin = d.join("carnet.glucose");
        let mut app = application(d);
        app.disque.attention.dossier = d.join(chemins::ATTENTION);
        noter(&mut app, "c1", "une idée");
        app.save_to(chemin.clone());
        image_suivante(&mut app);
        app.suivre_l_attention();
        (app, chemin)
    }

    /// Ce que décide un second lancement pendant que la première fenêtre tourne.
    fn second(app: &mut GlucoseApp, d: &Path, demande: Option<PathBuf>) -> Lancement {
        second_pendant(d, demande, || app.suivre_l_attention())
    }

    /// Ce que décide un second lancement pendant que `tour` se rejoue. Une épreuve qui attend
    /// `Ouvrir` y passe aussi : si personne ne répondait, elle l'obtiendrait quoi que l'on vise.
    fn second_pendant(d: &Path, demande: Option<PathBuf>, mut tour: impl FnMut()) -> Lancement {
        let d = d.to_path_buf();
        let autre = std::thread::spawn(move || decider(&d, demande, Duration::from_secs(10)));
        while !autre.is_finished() {
            tour();
            std::thread::sleep(Duration::from_millis(2));
        }
        autre.join().unwrap()
    }

    /// Chaque fichier de `d`, sa date et ses octets (une prise n'en a pas).
    fn etat(d: &Path) -> BTreeMap<PathBuf, (std::time::SystemTime, Vec<u8>)> {
        let mut tout = BTreeMap::new();
        for p in std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()) {
            if p.is_dir() {
                tout.extend(etat(&p));
            } else if p.is_file() {
                let date = std::fs::metadata(&p).unwrap().modified().unwrap();
                let octets = std::fs::read(&p).unwrap_or_default();
                tout.insert(p, (date, octets));
            }
        }
        tout
    }

    /// **Deux lancements, un dossier : le second rend la main et ne touche à rien** — sans
    /// argument comme sur ce document ; la première fenêtre le dit.
    #[test]
    fn test_205_le_second_lancement_rend_la_main_sans_rien_toucher() {
        let d = Dossier::nouveau("205");
        let (mut app, chemin) = premiere(&d);
        app.ui.current_toast = None;
        let avant = etat(&d);
        assert!(avant.contains_key(&chemin));

        let rendu = Lancement::RendreLaMain(chemin.clone());
        assert_eq!(second(&mut app, &d, None), rendu, "sans argument");
        assert_eq!(second(&mut app, &d, Some(chemin)), rendu, "sur ce document");
        assert_eq!(etat(&d), avant, "rien n'a bougé dans le dossier");
        assert!(app.ui.current_toast.is_some(), "la première est prévenue");
    }

    /// Un autre document demandé, ou un brouillon que personne ne tient, s'ouvrent.
    #[test]
    fn test_205_un_autre_travail_s_ouvre_toujours() {
        let d = Dossier::nouveau("205");
        let (mut app, _) = premiere(&d);
        let autre = d.join("autre.glucose");
        std::fs::write(&autre, b"{}").unwrap();
        let demande = Some(autre.clone());
        assert_eq!(
            second(&mut app, &d, demande.clone()),
            Lancement::Ouvrir(demande)
        );

        let brouillon = d.join(chemins::BROUILLONS).join("b.glucose");
        std::fs::create_dir_all(brouillon.parent().unwrap()).unwrap();
        std::fs::write(&brouillon, b"{}").unwrap();
        assert_eq!(second(&mut app, &d, None), Lancement::Ouvrir(None));
    }

    /// Tenu par un Glucose qui ne répond pas : la fenêtre s'ouvre, et dira qu'il est tenu.
    #[test]
    fn test_205_tenu_sans_reponse_la_fenetre_s_ouvre_et_le_dira() {
        let d = Dossier::nouveau("205");
        let (mut app, chemin) = premiere(&d);
        app.disque.attention.tenir(None, || {});
        let ouvrir = Lancement::Ouvrir(Some(chemin));
        assert_eq!(decider(&d, None, COURTE), ouvrir);
    }

    /// **La relance d'une mise à jour** part d'un Glucose qui a fermé son document et vit encore,
    /// sa porte ouverte : elle le rouvre, sinon plus aucune fenêtre ne resterait.
    #[test]
    fn test_205_un_document_ferme_se_rouvre_meme_si_sa_porte_repond() {
        let d = Dossier::nouveau("205");
        let (mut app, chemin) = premiere(&d);
        assert!(crate::persist::close::tests::fermer(&mut app));
        assert!(
            attention::prevenir(&d.join(chemins::ATTENTION), &chemin),
            "la porte vit encore"
        );
        // Elle répond, sans lâcher sa porte : seul le verrou rendu dit que le document est libre.
        let vue = || {
            app.disque.attention.a_ete_demandee();
        };
        assert_eq!(second_pendant(&d, None, vue), Lancement::Ouvrir(None));
        let demande = Some(chemin);
        assert_eq!(
            second_pendant(&d, demande.clone(), vue),
            Lancement::Ouvrir(demande)
        );
        drop(app);
    }

    /// **🐞 208 — la première fenêtre n'a pas de document nommé** : vierge, ou sur un brouillon, le
    /// second lancement lui rend la main au lieu d'ouvrir une fenêtre vide.
    #[test]
    fn test_208_une_fenetre_sans_nom_garde_la_main() {
        let d = Dossier::nouveau("208");
        let mut app = application(&d);
        app.disque.attention.dossier = d.join(chemins::ATTENTION);
        app.suivre_l_attention();
        app.ui.current_toast = None;
        let vierge = Lancement::RendreLaMain(d.join(chemins::BROUILLONS));
        assert_eq!(second(&mut app, &d, None), vierge);
        assert!(app.ui.current_toast.is_some(), "elle le dit");

        noter(&mut app, "c1", "une idée");
        image_suivante(&mut app);
        app.suivre_l_attention();
        let brouillon = app.disque.ecriture.as_ref().unwrap().chemin.clone();
        let rendu = Lancement::RendreLaMain(brouillon);
        assert_eq!(second(&mut app, &d, None), rendu);

        // Un autre brouillon attend, que personne ne tient : il se rouvre, à côté de celui-ci.
        std::fs::write(d.join(chemins::BROUILLONS).join("libre.glucose"), b"{}").unwrap();
        assert_eq!(second(&mut app, &d, None), Lancement::Ouvrir(None));
    }

    /// Une fenêtre vierge qui se ferme — pour une mise à jour, aussi — ne retient plus personne ;
    /// figée, elle ne passe pas pour prévenue.
    #[test]
    fn test_208_une_fenetre_qui_se_ferme_ou_figee_laisse_ouvrir() {
        let d = Dossier::nouveau("208");
        let mut app = application(&d);
        app.disque.attention.dossier = d.join(chemins::ATTENTION);
        app.suivre_l_attention();
        assert_eq!(decider(&d, None, COURTE), Lancement::Ouvrir(None), "figée");
        app.relancer_pour_installer(Path::new("rien"));
        let porte = d.join(chemins::ATTENTION);
        assert!(!attention::prevenir(&porte, &d.join(chemins::BROUILLONS)));
        app.suivre_l_attention();
        assert!(!attention::prevenir(&porte, &d.join(chemins::BROUILLONS)));
    }

    /// Personne ne tient rien : les deux commandes disent d'ouvrir, sans attendre.
    #[test]
    fn test_210_personne_il_faut_ouvrir() {
        let d = Dossier::nouveau("210");
        assert_eq!(rendre_la_main(&d, None), 1);
        attendre_son_tour(&d, None);
    }
}
