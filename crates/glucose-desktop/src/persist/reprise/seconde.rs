//! **🐞 205 — une seconde ouverture rend la main à la première** (fiche 443).
//!
//! Le verrou (🐞 56, fiche 285) empêche deux fenêtres d'écrire un document ; il n'empêchait pas la
//! seconde de s'ouvrir, vide, dans le même dossier. Un travail commencé là devenait un brouillon,
//! et l'enregistrer remplaçait le dernier document : le lancement suivant rouvrait l'autre.
//!
//! Avant toute fenêtre et toute écriture, le lancement cherche donc ce qu'il rouvrirait. Si un
//! autre Glucose le tient (le même verrou) et répond quand on frappe à sa porte
//! ([`super::super::attention`]), il n'y a rien à ouvrir ici.
//!
//! Un brouillon libre se rouvre toujours, et un autre document demandé aussi. Tenu par un Glucose
//! qui ne répond pas (il finit, ou il est figé), le document est demandé : l'ouverture dit alors
//! qu'il est tenu, comme `Ctrl+O`.

use super::super::{attention, verrou};
use super::{ce_qui_attend, souvenir};
use crate::chemins;
use std::path::{Path, PathBuf};

/// Ce qu'un lancement doit faire.
#[derive(Debug, PartialEq, Eq)]
pub enum Lancement {
    /// Ouvrir une fenêtre, sur ce document s'il y en a un de demandé.
    Ouvrir(Option<PathBuf>),
    /// La fenêtre qui tient ce document a répondu : finir ici, sans rien écrire.
    RendreLaMain(PathBuf),
}

/// **Ce que ce lancement doit faire**, dans ce dossier, sur `demande` s'il y en a un.
pub fn decider(dossier: &Path, demande: Option<PathBuf>) -> Lancement {
    let brouillons = dossier.join(chemins::BROUILLONS);
    let vise = match &demande {
        Some(d) => Some(d.clone()),
        None if ce_qui_attend(&brouillons).premier.is_none() => souvenir(&brouillons),
        None => None,
    };
    match vise.filter(|d| verrou::tenu_ailleurs(d)) {
        Some(d) if attention::demander(&dossier.join(chemins::ATTENTION), &d) => {
            Lancement::RendreLaMain(d)
        }
        Some(d) => Lancement::Ouvrir(Some(d)),
        None => Lancement::Ouvrir(demande),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::GlucoseApp;
    use crate::epreuve::Dossier;
    use crate::persist::disque::tests::{application, image_suivante, noter};
    use std::collections::BTreeMap;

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
        assert_eq!(decider(&d, None), rendu, "sans argument");
        assert_eq!(decider(&d, Some(chemin)), rendu, "sur ce document");
        assert_eq!(etat(&d), avant, "rien n'a bougé dans le dossier");

        let debut = std::time::Instant::now();
        while app.ui.current_toast.is_none() && debut.elapsed().as_secs() < 5 {
            app.suivre_l_attention();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.ui.current_toast.is_some(), "la première est prévenue");
    }

    /// Un autre document demandé, ou un brouillon que personne ne tient, s'ouvrent.
    #[test]
    fn test_205_un_autre_travail_s_ouvre_toujours() {
        let d = Dossier::nouveau("205");
        let (_app, _) = premiere(&d);
        let autre = d.join("autre.glucose");
        std::fs::write(&autre, b"{}").unwrap();
        let demande = Some(autre.clone());
        assert_eq!(decider(&d, demande.clone()), Lancement::Ouvrir(demande));

        let brouillon = d.join(chemins::BROUILLONS).join("b.glucose");
        std::fs::create_dir_all(brouillon.parent().unwrap()).unwrap();
        std::fs::write(&brouillon, b"{}").unwrap();
        assert_eq!(decider(&d, None), Lancement::Ouvrir(None));
    }

    /// Tenu par un Glucose qui ne répond pas : la fenêtre s'ouvre, et dira qu'il est tenu.
    #[test]
    fn test_205_tenu_sans_reponse_la_fenetre_s_ouvre_et_le_dira() {
        let d = Dossier::nouveau("205");
        let (mut app, chemin) = premiere(&d);
        app.disque.attention.tenir(None, || {});
        let ouvrir = Lancement::Ouvrir(Some(chemin));
        assert_eq!(decider(&d, None), ouvrir);
    }

    /// **La relance d'une mise à jour** part d'un Glucose qui a fermé son document et vit encore,
    /// sa porte ouverte : elle le rouvre, sinon plus aucune fenêtre ne resterait.
    #[test]
    fn test_205_un_document_ferme_se_rouvre_meme_si_sa_porte_repond() {
        let d = Dossier::nouveau("205");
        let (mut app, chemin) = premiere(&d);
        assert!(crate::persist::close::tests::fermer(&mut app));
        assert!(
            attention::demander(&d.join(chemins::ATTENTION), &chemin),
            "la porte vit encore"
        );
        assert_eq!(decider(&d, None), Lancement::Ouvrir(None));
        let demande = Some(chemin);
        assert_eq!(decider(&d, demande.clone()), Lancement::Ouvrir(demande));
        drop(app);
    }
}
