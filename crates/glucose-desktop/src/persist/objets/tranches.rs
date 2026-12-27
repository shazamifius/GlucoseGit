//! **Où se lit chaque image d'un document qu'on ouvre** : dans la tranche du fichier qui porte ses octets.

use super::{Objets, Source};
use glucose_core::persist::histoire;

/// **Chaque image que le document porte se lit dans sa tranche**, et la copie qu'une vidéo reçue
/// avait laissée à côté s'efface.
pub(in crate::persist) fn porter_les_liens(
    objets: &Objets,
    ouvert: &histoire::Ouvert,
    videos_recues: &std::path::Path,
) {
    porter_ses_tranches(objets, ouvert);
    for cle in ouvert.liens.keys().filter(|c| objets.est_scellee(c)) {
        // La copie qu'une vidéo reçue avait laissée à côté (🐞 35) : la clé que le document porte
        // n'en a plus besoin. Jamais pendant la séance : le décodeur et le lecteur l'ouvrent à
        // leur heure. Le nom vient de la clé : seul un fichier de ce dossier part.
        let _ =
            std::fs::remove_file(videos_recues.join(crate::chemins::nom_d_une_video_recue(cle)));
    }
}

/// Chaque image que le document porte se lit dans sa tranche.
pub(in crate::persist) fn porter_ses_tranches(objets: &Objets, ouvert: &histoire::Ouvert) {
    for (cle, empreinte) in &ouvert.liens {
        // Un objet vide n'est jamais une image : c'est ce que le défaut COLLER-2 a scellé.
        // Sans lui, l'image est introuvable : son fichier se retrouve à la main (ABSENT-1).
        if let Some(t) = ouvert.objets.get(empreinte).filter(|t| t.longueur > 0) {
            objets.poser(
                cle,
                Source::Tranche {
                    empreinte: *empreinte,
                    offset: t.offset,
                    longueur: t.longueur,
                },
            );
        }
    }
}
