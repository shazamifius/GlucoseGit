//! **Télécharger une adresse**, avec ce que Windows sait déjà faire (DEPOT-WEB-4).
//!
//! # Pourquoi WinHTTP, et pourquoi aucune dépendance de plus
//!
//! Télécharger en HTTPS demande une pile TLS, et en écrire une serait absurde ; en tirer une
//! de l'écosystème — `ureq`, `rustls`, leurs certificats — ajouterait une vingtaine de
//! caisses. Windows porte la sienne depuis toujours, celle de tous ses programmes :
//! **WinHTTP**, avec ses certificats, son proxy et ses mises à jour de sécurité. La caisse
//! `windows` est déjà là pour le dépôt ; il ne s'agit que d'en nommer un recoin de plus.
//!
//! La note [`decisions/02`](../../../../docs/carnet/decisions/02-TELECHARGER-CE-QU-ON-DEPOSE.md)
//! dit le reste. Ce module ne décide de rien : il reçoit une adresse déjà découpée et jugée
//! par [`super::sources`], et rend des octets ou la raison de n'en pas rendre.

use super::piste::{redirige, Etape, Piste};
use super::politique::Passe;
use super::sources::Adresse;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpQueryOption, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_CONNECTION_INFO, WINHTTP_DECOMPRESSION_FLAG_DEFLATE, WINHTTP_DECOMPRESSION_FLAG_GZIP,
    WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_CONNECTION_INFO,
    WINHTTP_OPTION_DECOMPRESSION, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_NEVER, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_LOCATION,
    WINHTTP_QUERY_STATUS_CODE,
};
use windows::Win32::Networking::WinSock::{
    AF_INET, AF_INET6, SOCKADDR_IN, SOCKADDR_IN6, SOCKADDR_STORAGE,
};

use super::DELAI;

/// Le délai de chaque étape, comme WinHTTP le compte : en millisecondes.
const DELAI_MS: i32 = DELAI.as_millis() as i32;

/// Une poignée WinHTTP, fermée quoi qu'il arrive.
pub(super) struct Poignee(pub(super) *mut core::ffi::c_void);

impl Drop for Poignee {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: la poignée n'est pas nulle, vient de WinHTTP, et ne se copie pas : elle n'est fermée qu'ici.
            unsafe { WinHttpCloseHandle(self.0).ok() };
        }
    }
}

impl Poignee {
    /// La poignée, ou l'étape qui a échoué.
    pub(super) fn ou(self, etape: &str) -> Result<Self, String> {
        if self.0.is_null() {
            Err(format!("{etape} : {}", windows::core::Error::from_thread()))
        } else {
            Ok(self)
        }
    }
}

/// **Les octets que cette adresse rend**, au plus `limite`, ou la raison de n'en pas rendre.
///
/// Seul un `200` compte : une redirection se rend à [`super::piste`], qui juge où elle mène (🐞 220), et tout le reste —
/// une page introuvable, un refus — n'est pas une image.
///
/// `piste` juge deux fois : le nom, avant que rien ne parte ; puis **qui a répondu** ([`juger_qui_repond`]), avant que
/// rien ne soit lu.
pub(super) fn telecharger(
    adresse: &Adresse,
    limite: usize,
    piste: &Piste,
    passe: &Passe,
) -> Result<Etape, super::Refus> {
    piste.juger_le_nom(adresse, passe)?;
    let requete = ouvrir(adresse, "GET", passe)?;
    // SAFETY: la requête est ouverte et vit dans `requete`. La session est synchrone : rien n'est gardé après le
    // retour.
    unsafe {
        WinHttpSendRequest(requete.requete.0, None, None, 0, 0, 0)
            .map_err(|e| raison("envoi", &e))?;
        WinHttpReceiveResponse(requete.requete.0, core::ptr::null_mut())
            .map_err(|e| raison("reponse", &e))?;
    }
    juger_qui_repond(&requete.requete, adresse, piste)?;
    let statut = u16::try_from(statut(&requete.requete)?).unwrap_or(u16::MAX);
    if redirige(statut) {
        if let Some(vers) = renvoi(&requete.requete) {
            return Ok(Etape::Ailleurs(vers));
        }
    }
    if statut != 200 {
        return Err(super::Refus::Statut(statut));
    }
    Ok(Etape::Octets(lire_le_corps(&requete.requete, limite)?))
}

/// **Qui a répondu, jugé avant que rien ne soit lu** (🐞 285). WinHTTP résout le nom lui-même, après nous : un serveur de
/// noms malveillant peut lui dire autre chose. La demande est alors déjà partie ; la réponse, elle, ne sort pas d'ici.
///
/// En direct, celui qui répond est au port demandé. À un autre port, c'est le mandataire du poste, souvent de la maison :
/// c'est lui qui a résolu, et il ne se juge pas.
fn juger_qui_repond(requete: &Poignee, adresse: &Adresse, piste: &Piste) -> Result<(), String> {
    let mut taille = core::mem::size_of::<WINHTTP_CONNECTION_INFO>() as u32;
    let mut infos = WINHTTP_CONNECTION_INFO {
        cbSize: taille,
        ..Default::default()
    };
    // SAFETY: la requête est ouverte, sa réponse reçue, et `infos` fait la taille dite.
    unsafe {
        WinHttpQueryOption(
            requete.0,
            WINHTTP_OPTION_CONNECTION_INFO,
            Some((&raw mut infos).cast()),
            &mut taille,
        )
    }
    .map_err(|e| raison("qui repond", &e))?;
    let pair = lire_l_adresse(infos.RemoteAddress).ok_or("on ne sait pas qui a répondu")?;
    if pair.port() != adresse.port {
        return Ok(());
    }
    piste.admettre(&[pair])
}

/// L'adresse que Windows a écrite là ; ni IPv4 ni IPv6 : aucune.
fn lire_l_adresse(brute: SOCKADDR_STORAGE) -> Option<SocketAddr> {
    let ou = &raw const brute;
    let (ip, port) = match brute.ss_family {
        AF_INET => {
            // SAFETY: sa famille dit ce qu'elle porte, et un `SOCKADDR_STORAGE` les contient toutes.
            let v4 = unsafe { ou.cast::<SOCKADDR_IN>().read() };
            (IpAddr::V4(Ipv4Addr::from(v4.sin_addr)), v4.sin_port)
        }
        AF_INET6 => {
            // SAFETY: comme ci-dessus.
            let v6 = unsafe { ou.cast::<SOCKADDR_IN6>().read() };
            (IpAddr::V6(Ipv6Addr::from(v6.sin6_addr)), v6.sin6_port)
        }
        _ => return None,
    };
    Some(SocketAddr::new(ip, u16::from_be(port)))
}

/// Où la réponse renvoie : son en-tête `Location`. WinHTTP dit d'abord sa taille, en octets, puis l'écrit.
fn renvoi(requete: &Poignee) -> Option<String> {
    let mut taille = 0u32;
    // SAFETY: la requête est empruntée, donc ouverte ; `taille` dit d'abord zéro sans tampon, puis la
    // longueur en octets de `texte`, que WinHTTP ne dépasse pas.
    let lire = |tampon: Option<*mut core::ffi::c_void>, taille: &mut u32| unsafe {
        WinHttpQueryHeaders(
            requete.0,
            WINHTTP_QUERY_LOCATION,
            PCWSTR::null(),
            tampon,
            taille,
            core::ptr::null_mut(),
        )
    };
    let _ = lire(None, &mut taille);
    let mut texte = vec![0u16; taille as usize / 2 + 1];
    taille = (texte.len() * 2) as u32;
    lire(Some(texte.as_mut_ptr().cast()), &mut taille).ok()?;
    texte.truncate(taille as usize / 2);
    String::from_utf16(&texte).ok().filter(|t| !t.is_empty())
}

/// **Envoie `corps` à cette adresse** (`POST`, en JSON) ou l'efface (`DELETE`), et rend le code
/// de la réponse — la boîte noire qui voyage. Le corps de la réponse n'est pas lu :
/// son code dit tout ce qu'il y a à savoir.
pub(super) fn envoyer(
    adresse: &Adresse,
    verbe: &str,
    corps: &[u8],
    passe: &Passe,
) -> Result<u16, String> {
    let requete = ouvrir(adresse, verbe, passe)?;
    let entetes: Vec<u16> = "Content-Type: application/json
"
    .encode_utf16()
    .collect();
    let longueur = u32::try_from(corps.len()).map_err(|_| "corps trop lourd".to_string())?;
    // SAFETY: la requête est ouverte ; `entetes` passe avec sa longueur, `corps` avec la sienne, et les
    // deux vivent jusqu'à la réponse reçue : la session est synchrone.
    unsafe {
        WinHttpSendRequest(
            requete.requete.0,
            Some(&entetes),
            (!corps.is_empty()).then_some(corps.as_ptr().cast()),
            longueur,
            longueur,
            0,
        )
        .map_err(|e| raison("envoi", &e))?;
        WinHttpReceiveResponse(requete.requete.0, core::ptr::null_mut())
            .map_err(|e| raison("reponse", &e))?;
    }
    Ok(statut(&requete.requete)? as u16)
}

/// **Pose une question à cette adresse et rend la réponse entière** : son code et
/// son corps, au plus `limite` octets. La réponse s'attend `demande.attente` — une IA pense avant
/// de répondre ; le délai se pose sur la requête seule, la session garde les siens.
pub(super) fn echanger(
    adresse: &Adresse,
    demande: &super::Requete,
    limite: usize,
    passe: &Passe,
) -> Result<super::Reponse, String> {
    let requete = ouvrir(adresse, demande.verbe, passe)?;
    let attente = i32::try_from(demande.attente.as_millis()).unwrap_or(i32::MAX);
    let en_tetes: String = demande
        .en_tetes
        .iter()
        .map(|(nom, valeur)| format!("{nom}: {valeur}\r\n"))
        .collect();
    let en_tetes: Vec<u16> = en_tetes.encode_utf16().collect();
    let longueur =
        u32::try_from(demande.corps.len()).map_err(|_| "corps trop lourd".to_string())?;
    // SAFETY: la requête est ouverte ; `en_tetes` passe avec sa longueur, le corps avec la sienne, et les
    // deux vivent jusqu'à la réponse reçue : la session est synchrone.
    unsafe {
        WinHttpSetTimeouts(requete.requete.0, DELAI_MS, DELAI_MS, DELAI_MS, attente)
            .map_err(|e| format!("delais : {e}"))?;
        WinHttpSendRequest(
            requete.requete.0,
            (!en_tetes.is_empty()).then_some(en_tetes.as_slice()),
            (!demande.corps.is_empty()).then_some(demande.corps.as_ptr().cast()),
            longueur,
            longueur,
            0,
        )
        .map_err(|e| raison("envoi", &e))?;
        WinHttpReceiveResponse(requete.requete.0, core::ptr::null_mut())
            .map_err(|e| raison("reponse", &e))?;
    }
    let statut = statut(&requete.requete)? as u16;
    let corps = lire_le_corps(&requete.requete, limite)?;
    Ok(super::Reponse { statut, corps })
}

/// **Ce qu'une étape a rencontré, dit en mots** (DEPOT-WEB-6) : la phrase de Windows est longue,
/// traduite, et ne dit pas l'essentiel — le réseau manquait-il, ou le serveur s'est-il tu ? Les
/// quatre causes qu'un dépôt rencontre ont leur nom ; les autres gardent celle de Windows.
///
/// Le 07/10, six épingles sont devenues six liens à seize secondes d'intervalle : le délai de
/// chaque étape, épuisé, et rien ne l'avait dit.
pub(super) fn raison(etape: &str, e: &windows::core::Error) -> String {
    // Les erreurs de WinHTTP arrivent en `HRESULT_FROM_WIN32` : le code est dans les seize bits
    // bas, sous la facilité 7.
    let code = e.code().0 as u32;
    let win32 = (code >> 16 == 0x8007).then_some(code & 0xFFFF);
    let dit = match win32 {
        Some(12002) => "délai dépassé",
        Some(12007) => "nom introuvable, le réseau manque peut-être",
        Some(12029) => "connexion impossible",
        Some(12030) => "connexion coupée",
        Some(12175) => "connexion sécurisée refusée",
        _ => return format!("{etape} : {e}"),
    };
    format!("{dit} ({etape})")
}

/// La requête, et ce qu'elle ne doit pas survivre : les champs se ferment dans l'ordre où ils
/// sont écrits — la requête, puis sa connexion. La session, elle, reste.
struct Requete {
    requete: Poignee,
    _connexion: Poignee,
}

/// **Une session par nom** (`Passe::nom_de_client`), que rien ne ferme : WinHTTP donne le nom à l'ouverture.
///
/// WinHTTP garde ses connexions ouvertes **par session** : une session par téléchargement
/// refaisait, à chaque fois, le nom, la connexion et la poignée de main chiffrée — deux fois par
/// épingle (la page, puis l'image), quelques centaines de millisecondes chaque fois. Un
/// navigateur garde les siennes ; dès la deuxième épingle, Glucose aussi. Les poignées de
/// session de WinHTTP se partagent entre fils : c'est l'usage qu'il prévoit.
struct Session(Poignee);

// SAFETY: une poignée de session WinHTTP s'emploie de n'importe quel fil, et celle-ci n'est
// jamais fermée.
unsafe impl Send for Session {}
// SAFETY: la même raison : WinHTTP admet plusieurs fils à la fois sur une session, et rien ne change
// `Session` une fois posée.
unsafe impl Sync for Session {}

type Tenue = std::sync::OnceLock<Option<Session>>;

/// La session de ce nom, ouverte la première fois qu'on en a besoin.
fn session(nom: &'static str) -> Result<*mut core::ffi::c_void, String> {
    static D_UN_NAVIGATEUR: Tenue = Tenue::new();
    static DE_GLUCOSE: Tenue = Tenue::new();
    let tenue = if nom == super::NAVIGATEUR {
        &D_UN_NAVIGATEUR
    } else {
        &DE_GLUCOSE
    };
    tenue
        .get_or_init(|| ouvrir_la_session(nom).ok().map(Session))
        .as_ref()
        .map(|s| s.0 .0)
        .ok_or_else(|| "session : WinHTTP refuse de s'ouvrir".into())
}

/// Ouvre la session, avec ses délais et la compression.
fn ouvrir_la_session(nom: &str) -> Result<Poignee, String> {
    // SAFETY: le nom et `toutes` vivent pendant leur appel ; la session n'est employée qu'une fois jugée non
    // nulle (`ou`), et `Poignee` la ferme si la suite échoue.
    unsafe {
        let session = Poignee(WinHttpOpen(
            &HSTRING::from(nom),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))
        .ou("session")?;
        WinHttpSetTimeouts(session.0, DELAI_MS, DELAI_MS, DELAI_MS, DELAI_MS)
            .map_err(|e| format!("delais : {e}"))?;
        // **Demander la page compressée, comme tout navigateur** (DEPOT-WEB-6). WinHTTP ne
        // le fait que si on le lui dit, et une page d'épingle pèse 1,2 Mo nue contre 127 Ko
        // en gzip : mesurée le 07/10, 20 s au lieu d'une, et jusqu'à 53 — assez pour qu'une
        // pause du serveur épuise le délai d'une étape, et qu'un dépôt devienne un lien.
        // WinHTTP décompresse lui-même ; un Windows qui ne sait pas (avant 8.1) refuse
        // l'option, et l'on télécharge comme avant.
        let toutes =
            (WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE).to_ne_bytes();
        WinHttpSetOption(Some(session.0), WINHTTP_OPTION_DECOMPRESSION, Some(&toutes)).ok();
        Ok(session)
    }
}

/// Ouvre la requête de cette adresse, de ce verbe (`GET`, `POST`…), dans la session de Glucose.
fn ouvrir(adresse: &Adresse, verbe: &str, passe: &Passe) -> Result<Requete, String> {
    let session = session(passe.nom_de_client())?;
    // SAFETY: la session ne se ferme jamais ; la connexion n'est employée que non nulle (`ou`) et vit plus
    // longtemps que sa requête (l'ordre des champs) ; la `HSTRING` vit jusqu'au retour de son appel.
    unsafe {
        let connexion = Poignee(WinHttpConnect(
            session,
            &HSTRING::from(adresse.hote.as_str()),
            adresse.port,
            0,
        ))
        .ou("connexion")?;
        Ok(Requete {
            requete: requete(&connexion, adresse, verbe)?,
            _connexion: connexion,
        })
    }
}

/// **La requête de cette adresse**, par cette connexion : celle de chaque demande, et celle d'un WebSocket. Un renvoi se rend
/// à l'appelant, comme toute réponse.
pub(super) fn requete(
    connexion: &Poignee,
    adresse: &Adresse,
    verbe: &str,
) -> Result<Poignee, String> {
    let drapeaux = if adresse.securise {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };
    let jamais = WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_ne_bytes();
    // SAFETY: la connexion est empruntée, donc ouverte ; chaque `HSTRING` et `jamais`, de la taille d'un `u32`,
    // vivent jusqu'au retour de leur appel ; la requête n'est employée que non nulle (`ou`).
    unsafe {
        let requete = Poignee(WinHttpOpenRequest(
            connexion.0,
            &HSTRING::from(verbe),
            &HSTRING::from(adresse.chemin.as_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            core::ptr::null(),
            drapeaux,
        ))
        .ou("requete")?;
        WinHttpSetOption(
            Some(requete.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&jamais),
        )
        .map_err(|e| raison("redirections", &e))?;
        Ok(requete)
    }
}

/// Le code de statut de la réponse.
pub(super) fn statut(requete: &Poignee) -> Result<u32, String> {
    let mut code = 0u32;
    let mut taille = core::mem::size_of::<u32>() as u32;
    // SAFETY: la requête est empruntée, donc ouverte ; `code` est un `u32`, le nombre que ce drapeau
    // demande, et `taille` est la sienne.
    unsafe {
        WinHttpQueryHeaders(
            requete.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut code as *mut u32).cast()),
            &mut taille,
            core::ptr::null_mut(),
        )
        .map_err(|e| format!("statut : {e}"))?;
    }
    Ok(code)
}

/// Le corps de la réponse, lu par morceaux jusqu'au bout — ou jusqu'à la limite.
fn lire_le_corps(requete: &Poignee, limite: usize) -> Result<Vec<u8>, String> {
    let mut corps = Vec::new();
    loop {
        let mut disponible = 0u32;
        // SAFETY: la requête est empruntée, donc ouverte ; `disponible` est local, et l'appel synchrone.
        unsafe { WinHttpQueryDataAvailable(requete.0, &mut disponible) }
            .map_err(|e| raison("lecture", &e))?;
        if disponible == 0 {
            return Ok(corps);
        }
        let debut = corps.len();
        corps.resize(debut + disponible as usize, 0);
        let mut lus = 0u32;
        // SAFETY: `corps` vient de grandir de `disponible` octets après `debut` : la lecture y tient ; `lus`
        // est local, et l'appel synchrone ne garde ni l'un ni l'autre.
        unsafe {
            WinHttpReadData(
                requete.0,
                corps[debut..].as_mut_ptr().cast(),
                disponible,
                &mut lus,
            )
        }
        .map_err(|e| raison("lecture", &e))?;
        corps.truncate(debut + lus as usize);
        if corps.len() > limite {
            return Err(format!("plus de {} Mo", limite / (1024 * 1024)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{lire_l_adresse, raison};
    use std::net::SocketAddr;
    use windows::core::{Error, HRESULT};
    use windows::Win32::Networking::WinSock::{SOCKADDR_INET, SOCKADDR_STORAGE};

    /// L'adresse de qui a répondu se relit telle que Windows l'écrit ; une famille inconnue n'en est pas une (🐞 285).
    #[test]
    fn piste_285_l_adresse_de_qui_repond_se_relit() {
        for ecrite in ["192.168.1.9:8080", "[fd00::1]:443"] {
            let ecrite: SocketAddr = ecrite.parse().expect("une adresse");
            let mut brute = SOCKADDR_STORAGE::default();
            // SAFETY: un `SOCKADDR_STORAGE` contient toute adresse, à son alignement.
            unsafe {
                (&raw mut brute)
                    .cast::<SOCKADDR_INET>()
                    .write(ecrite.into())
            };
            assert_eq!(lire_l_adresse(brute), Some(ecrite));
        }
        assert_eq!(lire_l_adresse(SOCKADDR_STORAGE::default()), None);
    }

    /// L'erreur que WinHTTP rend pour ce code Win32, telle qu'elle remonte d'un appel.
    fn erreur(win32: u32) -> Error {
        Error::from_hresult(HRESULT((0x8007_0000 | win32) as i32))
    }

    /// **Les causes qu'un dépôt rencontre se disent en mots** (DEPOT-WEB-6), et les autres
    /// gardent la phrase de Windows : le 07/10, « délai dépassé » est ce qu'il fallait lire.
    #[test]
    fn test_les_causes_d_un_depot_rate_se_disent_en_mots() {
        assert_eq!(raison("reponse", &erreur(12002)), "délai dépassé (reponse)");
        assert_eq!(
            raison("envoi", &erreur(12029)),
            "connexion impossible (envoi)"
        );
        assert!(raison("envoi", &erreur(12007)).starts_with("nom introuvable"));
        assert!(raison("lecture", &erreur(5)).starts_with("lecture : "));
    }
}
