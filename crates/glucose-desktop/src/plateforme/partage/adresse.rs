//! **Quelles adresses Glucose ouvre pour une autre application.**
//!
//! Une application partage un fichier en donnant son adresse, et c'est Glucose qui l'ouvre, avec ses droits à lui. Une
//! adresse de ses propres fichiers lui ferait donc lire son dossier privé — ses documents, son identité — et les poser
//! sur un canevas peut-être partagé.

/// **Cette adresse s'ouvre-t-elle ?** Seulement `content://`, chez une autre application que `paquet`, la nôtre.
///
/// `file://` désigne un chemin, que Glucose lirait lui-même. L'autorité peut porter un utilisateur
/// (`0@com.exemple.fichiers`) : Android l'ôte avant de chercher le fournisseur, donc ici aussi. Tous nos fournisseurs
/// portent le nom de notre paquet, puis un point.
pub fn admise(schema: &str, autorite: &str, paquet: &str) -> bool {
    let chez = autorite.rsplit('@').next().unwrap_or(autorite);
    let a_nous = chez
        .get(..paquet.len())
        .is_some_and(|debut| debut.eq_ignore_ascii_case(paquet))
        && matches!(chez.as_bytes().get(paquet.len()), None | Some(b'.'));
    schema == "content" && !chez.is_empty() && !a_nous
}

#[cfg(test)]
mod tests {
    use super::admise;

    const NOUS: &str = "com.glucose.app";

    #[test]
    fn partage_309_le_fichier_d_une_autre_application_s_ouvre() {
        for chez in [
            "com.android.externalstorage.documents",
            "com.google.android.apps.docs.storage",
            "10@media",
            "com.glucose.apprendre.fichiers",
        ] {
            assert!(admise("content", chez, NOUS), "{chez}");
        }
    }

    #[test]
    fn partage_309_nos_propres_fichiers_ne_s_ouvrent_pas() {
        for chez in [
            "com.glucose.app.fichiers",
            "0@com.glucose.app.fichiers",
            "a@0@com.glucose.app.fichiers",
            "com.glucose.app",
            "COM.glucose.app.fichiers",
        ] {
            assert!(!admise("content", chez, NOUS), "{chez}");
        }
    }

    #[test]
    fn partage_309_un_chemin_ou_une_adresse_sans_fournisseur_ne_s_ouvre_pas() {
        for schema in ["file", "android.resource", "http", "", "CONTENT"] {
            assert!(!admise(schema, "com.exemple.fichiers", NOUS), "{schema}");
        }
        assert!(!admise("content", "", NOUS));
        assert!(!admise("content", "0@", NOUS));
    }

    /// 🐞 313 — partagée, choisie ou collée, une adresse ne s'ouvre qu'une fois jugée : une seule méthode de l'activité
    /// ouvre, et elle demande d'abord.
    #[test]
    fn partage_313_une_seule_porte_ouvre_et_elle_juge() {
        let depot = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../android/app/src");
        let activite = depot.join("main/java/com/glucose/app/MainActivity.java");
        let activite = std::fs::read_to_string(activite).expect("l'activité Java");
        let ouvertures: usize = [
            "openAssetFileDescriptor",
            "openFileDescriptor",
            "openInputStream",
            "openTypedAsset",
        ]
        .iter()
        .map(|o| activite.matches(&format!("{o}(")).count())
        .sum();
        assert_eq!(ouvertures, 1, "une seule porte");
        let (_, porte) = activite
            .split_once("private long[] ouvrirLesAdresses(")
            .expect("la porte");
        let avant = porte.split("openAssetFileDescriptor(").next();
        assert!(
            avant.is_some_and(|a| a.contains("!adresseAdmise(")),
            "jugée"
        );
    }
}
