//! **Ce qu'une ouverture dit d'un fichier abîmé** : ce qui s'est passé, ce qui n'est pas montré, et la sortie.

use crate::persist::disque::Abime;
use crate::persist::human_size;
use crate::persist::recuperation::dans;
use std::path::Path;

/// **Un en-tête abîmé, réparé** (fiche 330), en français simple : dit une fois — rouvert, le
/// fichier est intact et ne dit plus rien.
pub(in crate::persist) fn dire_la_reparation(copie: &Path, au_telephone: bool) -> String {
    format!(
        "Un endroit abîmé de son histoire a été réparé : rien n'est perdu. Le fichier d'avant la \
         réparation est gardé{}",
        dans(copie, au_telephone)
    )
}

/// **Ce qu'une ouverture dit d'un fichier abîmé ou qui ne s'écrit pas sur place** (🐞 100 ;
/// fiche 328), en français simple (il ne code pas) — un document nommé
/// (`nom`) comme son travail non enregistré rouvert au lancement (`None`) : ce qui s'est passé,
/// combien de changements ne sont pas montrés, que rien n'a changé, et la sortie. `None` : un
/// fichier intact qui s'écrit sur place, rien à dire.
pub(in crate::persist) fn dire_le_refus(
    refus: Option<&str>,
    abime: Abime,
    nom: Option<&str>,
    enregistrer: &str,
) -> Option<String> {
    let sortie = format!("{enregistrer} enregistrera ton travail dans un nouveau fichier.");
    const AVANT: &str = "Glucose l'a ouvert tel qu'il était juste avant l'endroit abîmé, sans \
                         rien y changer";
    const SAUTE: &str = "Glucose l'a sauté et a ouvert tout ce qui le suit.";
    let saute = if abime == Abime::Saute {
        format!(" Un endroit de son histoire est abîmé : {SAUTE}")
    } else {
        String::new()
    };
    let dit = match (abime, refus, nom) {
        (Abime::Arrete(n), _, Some(nom)) => {
            format!("« {nom} » est abîmé. {AVANT} : {} {sortie}", pas_montres(n))
        }
        (Abime::Arrete(n), _, None) => format!(
            "Ton travail non enregistré est revenu, mais une partie est abîmée. {AVANT} : {} \
             {sortie}",
            pas_montres(n)
        ),
        (_, Some(r), Some(nom)) => format!(
            "Glucose ne peut pas écrire dans « {nom} » ({r}). Il l'a ouvert sans rien y changer.\
             {saute} {sortie}"
        ),
        (_, Some(r), None) => format!(
            "Ton travail non enregistré est revenu, mais Glucose ne peut pas écrire dans son \
             fichier ({r}).{saute} {sortie}"
        ),
        (Abime::Saute, None, Some(nom)) => format!("« {nom} » est abîmé à un endroit : {SAUTE}"),
        (Abime::Saute, None, None) => format!(
            "Ton travail non enregistré est revenu, mais un endroit de son fichier est abîmé : \
             {SAUTE} {enregistrer} pour lui donner un nom."
        ),
        (Abime::Intact, None, _) => return None,
    };
    Some(dit)
}

/// Combien de changements l'ouverture ne montre pas — le geste où le rejeu s'arrête et ceux
/// qui le suivent —, et qu'ils restent dans le fichier.
fn pas_montres(n: usize) -> String {
    match n {
        1 => "le dernier changement n'est pas montré ; il reste dans le fichier.".to_string(),
        n => format!(
            "les {n} derniers changements ne sont pas montrés ; ils restent dans le fichier."
        ),
    }
}

/// Ce qu'une ouverture dit d'une fin ignorée : sa taille, et où elle a été mise de côté —
/// rien n'est recouvert sans l'avoir été (FIN-1). Sans lieu, le document ne s'écrit pas sur
/// place, et la fin n'a pas été touchée.
pub(in crate::persist) fn dire_la_fin(
    octets: u64,
    cote: Option<&Path>,
    au_telephone: bool,
) -> String {
    let taille = human_size(usize::try_from(octets).unwrap_or(usize::MAX));
    match cote {
        Some(p) => format!(
            ", la fin d'un enregistrement interrompu ({taille}) mise de côté{}",
            dans(p, au_telephone)
        ),
        None => format!(", la fin d'un enregistrement interrompu ({taille}) laissée intacte"),
    }
}
