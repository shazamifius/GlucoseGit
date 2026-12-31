//! **Le relais est plein** (🐞 325, fiche 545 § 12) : son hébergeur compte cent mille demandes par jour, puis répond à sa place,
//! l'erreur 1027, jusqu'à minuit en temps universel ([limites](https://developers.cloudflare.com/workers/platform/limits/)).
//! Rien ne se perd, et rien ne se répare d'ici : le dire, avec l'heure du retour.
//!
//! **Sous quel statut elle arrive, sa documentation ne le dit pas** : on la reconnaît à son numéro, dans le corps. Un 429
//! (« trop de demandes »), que notre relais ne donne jamais, vient de lui aussi, sans dire pour combien de temps.

use crate::plateforme::heure::heure_locale;

/// Ce que l'hébergeur écrit dans sa page.
const PLEIN: &str = "1027";
const JOUR: u64 = 86_400;
const DEBUT: &str = "le serveur refuse l'ouverture : ";

/// La raison d'une ouverture refusée : le statut, et le numéro de l'hébergeur s'il est dans ce qu'on a reçu du corps.
pub(super) fn refusee(statut: &str, corps: &[u8]) -> String {
    let plein = corps.windows(PLEIN.len()).any(|f| f == PLEIN.as_bytes());
    let numero = if plein {
        format!(" ({PLEIN})")
    } else {
        String::new()
    };
    format!("{DEBUT}{statut}{numero}")
}

/// Ce que cette raison veut dire à qui partage ; `None` : ce n'est pas cela. `maintenant`, en secondes depuis 1970.
pub fn dire(raison: &str, maintenant: u64) -> Option<String> {
    let statut = raison.strip_prefix(DEBUT)?;
    let pour_la_journee = statut.ends_with("(1027)");
    if !pour_la_journee && !statut.split_whitespace().take(2).any(|mot| mot == "429") {
        return None;
    }
    let minuit = (maintenant / JOUR + 1) * JOUR;
    let ici = i64::try_from(minuit * 1000).ok().and_then(heure_locale);
    let retour = match ici {
        Some(h) => format!("{} h {:02}", h.heure, h.minute),
        None => "minuit, en temps universel".into(),
    };
    Some(match pour_la_journee {
        true => format!(
            "Le service de partage est plein pour aujourd'hui : il revient à {retour}. Ton document reste entier sur cet \
             appareil, et ce que tu y fais partira à ce moment-là."
        ),
        false => format!(
            "Le service de partage est plein : Glucose réessaie, et s'il l'est pour la journée, il revient à {retour}. Ton \
             document reste entier sur cet appareil, et ce que tu y fais partira à ce moment-là."
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIDI: u64 = 1_798_113_600;

    #[test]
    fn plein_325_le_relais_plein_se_dit() {
        let cle = "dGhlIHNhbXBsZSBub25jZQ==";
        let refus = |reponse: &str| {
            super::super::trames::lire_la_reponse(reponse.as_bytes(), cle).expect_err("refusée")
        };
        let jour = refus("HTTP/1.1 503 Service Unavailable\r\nServer: x\r\n\r\nerror code: 1027");
        let dit = dire(&jour, MIDI).expect("plein");
        assert!(dit.contains("plein pour aujourd'hui"), "{dit}");
        assert!(dit.contains("reste entier"), "{dit}");
        // Le minuit d'après, pas celui d'avant : la même heure ici, à la seconde qui le précède comme à midi.
        assert_eq!(dire(&jour, MIDI + JOUR / 2 - 1).as_ref(), Some(&dit));
        if let Some(h) = heure_locale((MIDI + JOUR / 2) as i64 * 1000) {
            let heure = format!("il revient à {} h {:02}.", h.heure, h.minute);
            assert!(dit.contains(&heure), "{dit}");
        }
        // Sous Windows, le code seul.
        for flot in [
            refus("HTTP/1.1 429 Too Many Requests\r\n\r\n"),
            refusee("429", b""),
        ] {
            let dit = dire(&flot, MIDI).expect("plein");
            assert!(dit.contains("Glucose réessaie"), "{dit}");
        }
        for autre in [
            refus("HTTP/1.1 403 Forbidden\r\nRay: 1027\r\n\r\ncette salle est fermée"),
            refus("HTTP/1.1 503 dans 429 s\r\n\r\n"),
            "pas de réseau (1027)".into(),
        ] {
            assert_eq!(dire(&autre, MIDI), None, "{autre}");
        }
    }
}
