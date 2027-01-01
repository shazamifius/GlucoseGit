//! Jeté, puis repris : le document est entier à chaque étape, et rien n'est jamais écrasé.

use super::*;
use crate::persist::disque::tests::dossier;

fn ecrire(chemin: &Path, texte: &str) {
    std::fs::write(chemin, texte).expect("un fichier");
}

fn lire(chemin: &Path) -> String {
    std::fs::read_to_string(chemin).unwrap_or_else(|e| format!("{} : {e}", chemin.display()))
}

#[test]
fn jeter_732_les_noms_se_suivent() {
    let noms: Vec<_> = noms(Path::new("/d/Été.v2.glucose")).take(3).collect();
    let attendus = [
        "/d/Été.v2.glucose",
        "/d/Été.v2 2.glucose",
        "/d/Été.v2 3.glucose",
    ];
    assert_eq!(noms, attendus.map(PathBuf::from));
}

/// Le téléphone : deux documents du même nom, jetés l'un après l'autre, se reprennent tous les deux.
#[test]
fn jeter_732_les_jetes_du_telephone_se_reprennent() {
    let d = dossier("jetes-732");
    let place = d.join("Vacances.glucose");
    for texte in ["un", "deux"] {
        ecrire(&place, texte);
        let jete = ranger_parmi_les_jetes(&place).expect("jeté");
        assert!(!place.exists());
        assert_eq!(lire(&jete.ou), texte);
    }
    let jetes = les_jetes(&d);
    assert_eq!(jetes.len(), 2);
    ecrire(&place, "trois");
    let mut revenus: Vec<_> = jetes
        .iter()
        .map(|j| lire(&j.reprendre().expect("repris")))
        .collect();
    revenus.sort();
    assert_eq!(revenus, ["deux", "un"]);
    assert_eq!(lire(&place), "trois", "jamais écrasé");
    assert!(les_jetes(&d).is_empty());
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod libres {
    use super::super::bureau::{celle_du_disque, jeter_vers};
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn moi() -> u32 {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(dossier("moi-732"))
            .expect("un dossier")
            .uid()
    }

    /// **La fiche dit d'où il vient**, comme les gestionnaires de fichiers la lisent ; reprendre l'efface.
    #[test]
    fn jeter_732_la_fiche_dit_d_ou_il_vient() {
        let d = dossier("corbeille-732");
        let (place, maison) = (d.join("Été 100%.glucose"), d.join("Trash"));
        ecrire(&place, "mon travail");
        let jete = jeter_vers(&place, &maison, moi()).expect("jeté");
        assert!(!place.exists());
        assert_eq!(jete.ou, maison.join("files/Été 100%.glucose"));
        assert_eq!(lire(&jete.ou), "mon travail");
        let fiche = lire(&maison.join("info/Été 100%.glucose.trashinfo"));
        let lignes: Vec<_> = fiche.lines().collect();
        assert_eq!(lignes[0], "[Trash Info]");
        assert!(lignes[1].starts_with("Path=/"), "{fiche}");
        assert!(
            lignes[1].ends_with("/%C3%89t%C3%A9%20100%25.glucose"),
            "{fiche}"
        );
        let date = lignes[2].strip_prefix("DeletionDate=").expect("sa date");
        assert_eq!((date.len(), &date[10..11]), (19, "T"), "{fiche}");

        assert_eq!(jete.reprendre(), Ok(place.clone()));
        assert_eq!(lire(&place), "mon travail");
        let reste = std::fs::read_dir(maison.join("info"))
            .expect("les fiches")
            .count();
        assert_eq!(reste, 0);
    }

    /// Deux fois le même nom, et un fichier que la corbeille tient sans fiche : chacun garde le sien.
    #[test]
    fn jeter_732_un_nom_deja_a_la_corbeille_n_est_pas_ecrase() {
        let d = dossier("corbeille-pris-732");
        let (place, maison) = (d.join("a.glucose"), d.join("Trash"));
        std::fs::create_dir_all(maison.join("files")).expect("la corbeille");
        ecrire(&maison.join("files/a.glucose"), "sans fiche");
        ecrire(&place, "un");
        let un = jeter_vers(&place, &maison, moi()).expect("jeté");
        ecrire(&place, "deux");
        let deux = jeter_vers(&place, &maison, moi()).expect("jeté");
        assert_eq!(lire(&maison.join("files/a.glucose")), "sans fiche");
        assert_eq!((lire(&un.ou), lire(&deux.ou)), ("un".into(), "deux".into()));
        let fiches = std::fs::read_dir(maison.join("info"))
            .expect("les fiches")
            .count();
        assert_eq!(fiches, 2, "celle qui n'a pas servi est partie");
        assert_eq!(un.reprendre(), Ok(place.clone()));
        assert_eq!(deux.reprendre(), Ok(d.join("a 2.glucose")));
    }

    /// Refusé, le fichier reste, et aucune fiche ne dit qu'il est parti.
    #[test]
    fn jeter_732_refuse_il_reste_ou_il_est() {
        let d = dossier("corbeille-refus-732");
        let maison = d.join("Trash");
        let rien = d.join("absent.glucose");
        assert!(jeter_vers(&rien, &maison, moi()).is_err());
        let place = d.join("a.glucose");
        ecrire(&place, "un");
        ecrire(&maison, "un fichier à la place de la corbeille");
        assert!(jeter_vers(&place, &maison, moi()).is_err());
        assert_eq!(lire(&place), "un");
    }

    /// **La corbeille d'un autre disque** : la commune seulement si elle est sûre ; jamais un lien.
    #[test]
    fn jeter_732_la_corbeille_d_un_autre_disque_est_sure() {
        let d = dossier("corbeille-disque-732");
        let sienne = d.join(format!(".Trash-{}", moi()));
        std::fs::create_dir_all(d.join(".Trash")).expect("la commune");
        assert_eq!(
            celle_du_disque(&d, moi()),
            Some(sienne.clone()),
            "sans bit collant"
        );
        let collant = std::fs::Permissions::from_mode(0o1777);
        std::fs::set_permissions(d.join(".Trash"), collant).expect("collant");
        let commune = d.join(".Trash").join(moi().to_string());
        assert_eq!(celle_du_disque(&d, moi()), Some(commune.clone()));
        std::fs::remove_dir(&commune).expect("vide");
        std::fs::remove_dir(&sienne).expect("vide");
        std::fs::create_dir_all(d.join("chez-un-autre")).expect("un dossier");
        for lien in [&commune, &sienne] {
            std::os::unix::fs::symlink(d.join("chez-un-autre"), lien).expect("un lien");
        }
        assert_eq!(celle_du_disque(&d, moi()), None);
    }
}

/// Sur la vraie Corbeille : jeté, elle dit où ; repris, il est entier à sa place, et n'écrase pas qui l'a prise.
#[cfg(any(windows, target_os = "macos"))]
#[test]
fn jeter_732_la_vraie_corbeille_rend_ce_qu_elle_prend() {
    let d = dossier("corbeille-vraie-732");
    let place = d.join("Vacances.glucose");
    ecrire(&place, "mon travail");
    let jete = jeter(&place);
    // Wine n'a pas de Corbeille : il refuse tout. Un vrai Windows, lui, doit jeter.
    if std::env::var_os("WINEPREFIX").is_some() && la_corbeille_a_refuse(&place) {
        return assert_eq!(lire(&place), "mon travail");
    }
    let jete = jete.expect("jeté");
    assert!(!place.exists() && jete.ou.exists(), "{jete:?}");
    ecrire(&place, "un autre");
    let revenu = jete.reprendre().expect("repris");
    assert_eq!(lire(&revenu), "mon travail");
    assert_eq!(lire(&place), "un autre");
    // Le même chemin, lettre pour lettre : c'est sous lui que son partage est retenu.
    assert_eq!(revenu.parent(), place.parent());
    std::fs::remove_file(&place).expect("libre");
    let jete = jeter(&revenu).expect("jeté encore");
    assert_eq!(jete.reprendre(), Ok(revenu));
}

/// **Ce Windows n'a pas voulu de ce document** : il est donc toujours à sa place. Les épreuves qui jettent pour voir la suite s'arrêtent
/// là, une fois dit qu'il est entier ; `jeter_732_la_vraie_corbeille_rend_ce_qu_elle_prend` est la seule à exiger qu'il parte.
pub(crate) fn la_corbeille_a_refuse(document: &Path) -> bool {
    cfg!(windows) && document.exists()
}

/// **Quoi que réponde la Corbeille, rien ne se perd** : rendu, il y est ; refusé, il est à sa place, intact. Vrai aussi sous Wine, dont
/// la corbeille n'est pas celle de Windows.
#[cfg(windows)]
#[test]
fn jeter_737_refuse_ou_jete_il_n_est_jamais_perdu() {
    let d = dossier("corbeille-perdu-737");
    let place = d.join("Vacances.glucose");
    ecrire(&place, "mon travail");
    match jeter(&place) {
        Ok(jete) => assert_eq!(lire(&jete.ou), "mon travail"),
        Err(e) => assert_eq!(lire(&place), "mon travail", "{e}"),
    }
}
