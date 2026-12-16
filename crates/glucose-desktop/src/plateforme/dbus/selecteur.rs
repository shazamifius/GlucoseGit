//! **Le sélecteur de fichier du portail** (`org.freedesktop.portal.FileChooser`, decisions/23,
//! étape 2) : la fenêtre de fichier du bureau — celle de GNOME, de KDE… —, demandée par notre
//! client D-Bus, sans `rfd` ni `ashpd`.
//!
//! Le portail répond tout de suite par une **demande** (un objet `Request`), puis, quand la
//! personne a choisi, la demande émet `Response` : 0 et ce qu'elle a choisi, 1 si elle a renoncé, 2
//! si le choix s'est fini autrement — fermer la fenêtre, pour le portail de GTK : renoncer aussi. On s'abonne à ce signal **avant** d'appeler — le chemin de la
//! demande se connaît d'avance : notre nom unique et un jeton à nous (`handle_token`) — pour ne
//! jamais le manquer. Un portail d'avant 0.9 donne un autre chemin : on s'y abonne aussi.
//!
//! On attend la personne aussi longtemps qu'elle prend ; mais si le portail meurt
//! (`NameOwnerChanged`), le choix échoue au lieu d'attendre une réponse qui ne viendra plus.
//!
//! Spécification : `flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.FileChooser.html`
//! et `…/doc-org.freedesktop.portal.Request.html`.

use super::valeur::Valeur;
use super::{desechapper, Appel, Bus, Recu};
use crate::dialogue::Mode;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const PORTAIL: &str = "org.freedesktop.portal.Desktop";

/// Ce qu'on demande au portail.
pub struct Demande<'a> {
    pub mode: Mode,
    /// Les filtres, chacun un nom et ses extensions (`jpg`, `png`…).
    pub filtres: &'a [(String, Vec<String>)],
    /// Le nom proposé, pour enregistrer.
    pub nom: Option<&'a str>,
    /// La fenêtre parente (`x11:…`, `wayland:…`), ou rien.
    pub parent: &'a str,
}

/// **Ouvre le sélecteur et rend ce que la personne a choisi** — rien si elle a renoncé. Le titre
/// reste vide : le portail met le sien, dans la langue du bureau.
pub fn choisir(bus: &mut Bus, d: &Demande<'_>) -> Result<Option<Vec<PathBuf>>, String> {
    static COMPTE: AtomicU32 = AtomicU32::new(0);
    let jeton = format!("glucose{}", COMPTE.fetch_add(1, Relaxed));
    let expediteur = bus.nom.trim_start_matches(':').replace('.', "_");
    let attendu = format!("/org/freedesktop/portal/desktop/request/{expediteur}/{jeton}");
    bus.abonner(&regle_reponse(&attendu))?;
    bus.abonner(&format!(
        "type='signal',sender='org.freedesktop.DBus',interface='org.freedesktop.DBus',\
         member='NameOwnerChanged',arg0='{PORTAIL}'"
    ))?;
    let arguments = [
        Valeur::Texte(d.parent.into()),
        Valeur::Texte(String::new()),
        options(d, &jeton),
    ];
    let reponse = bus.appeler(&Appel {
        destination: Some(PORTAIL),
        chemin: "/org/freedesktop/portal/desktop",
        interface: Some("org.freedesktop.portal.FileChooser"),
        membre: if d.mode == Mode::Enregistrer {
            "SaveFile"
        } else {
            "OpenFile"
        },
        arguments: &arguments,
    })?;
    let Some(Valeur::Chemin(demande)) = reponse.first() else {
        return Err("le portail n'a pas rendu sa demande".into());
    };
    if *demande != attendu {
        bus.abonner(&regle_reponse(demande))?;
    }
    bus.attendre(|recu| issue(recu, demande))?
}

/// La règle qui ne laisse passer que la réponse de cette demande.
fn regle_reponse(demande: &str) -> String {
    format!(
        "type='signal',sender='{PORTAIL}',interface='org.freedesktop.portal.Request',\
         member='Response',path='{demande}'"
    )
}

/// **Ce que ce signal dit du choix**, s'il en parle : la réponse de notre demande, ou le portail
/// qui disparaît.
pub fn issue(recu: &Recu, demande: &str) -> Option<Result<Option<Vec<PathBuf>>, String>> {
    match (recu.membre.as_deref(), recu.corps.as_slice()) {
        (Some("Response"), [Valeur::U32(code), Valeur::Tableau(_, resultats)])
            if recu.chemin.as_deref() == Some(demande) =>
        {
            // 2 (« fini autrement ») est aussi un renoncement : le portail de GTK le rend quand on
            // ferme sa fenêtre — l'essai du 17/12. Un échec ferait rouvrir un sélecteur.
            Some(Ok((*code == 0).then(|| {
                uris(resultats).filter_map(chemin_de_l_uri).collect()
            })))
        }
        (
            Some("NameOwnerChanged"),
            [Valeur::Texte(nom), Valeur::Texte(_), Valeur::Texte(nouveau)],
        ) if nom == PORTAIL && nouveau.is_empty() => {
            Some(Err("le portail s'est arrêté pendant le choix".into()))
        }
        _ => None,
    }
}

/// Les adresses que rend le portail (`uris`, un `as`).
fn uris(resultats: &[Valeur]) -> impl Iterator<Item = &str> {
    resultats
        .iter()
        .filter_map(|e| match e {
            Valeur::Entree(cle, valeur) if **cle == Valeur::Texte("uris".into()) => {
                match valeur.deballee() {
                    Valeur::Tableau(_, l) => Some(l),
                    _ => None,
                }
            }
            _ => None,
        })
        .flatten()
        .filter_map(|v| match v {
            Valeur::Texte(t) => Some(t.as_str()),
            _ => None,
        })
}

/// **Le chemin d'une adresse `file://`** — sans hôte ou `localhost`, ses octets échappés en `%xx`
/// rendus tels quels : un nom de fichier n'est pas forcément de l'UTF-8.
pub fn chemin_de_l_uri(uri: &str) -> Option<PathBuf> {
    let reste = uri.strip_prefix("file://")?;
    let debut = reste.find('/')?;
    if !matches!(&reste[..debut], "" | "localhost") {
        return None;
    }
    Some(OsString::from_vec(desechapper(&reste[debut..])).into())
}

/// Les options de l'appel (`a{sv}`).
fn options(d: &Demande<'_>, jeton: &str) -> Valeur {
    let entree = |cle: &str, v: Valeur| {
        Valeur::Entree(
            Box::new(Valeur::Texte(cle.into())),
            Box::new(Valeur::Variante(Box::new(v))),
        )
    };
    let mut o = vec![
        entree("handle_token", Valeur::Texte(jeton.into())),
        entree("modal", Valeur::Booleen(true)),
    ];
    match d.mode {
        Mode::Plusieurs => o.push(entree("multiple", Valeur::Booleen(true))),
        Mode::Dossier => o.push(entree("directory", Valeur::Booleen(true))),
        Mode::Un | Mode::Enregistrer => {}
    }
    if d.mode != Mode::Dossier && !d.filtres.is_empty() {
        let filtres = d
            .filtres
            .iter()
            .map(|(nom, ext)| filtre(nom, ext))
            .collect();
        o.push(entree(
            "filters",
            Valeur::Tableau("(sa(us))".into(), filtres),
        ));
    }
    if let (Mode::Enregistrer, Some(nom)) = (d.mode, d.nom) {
        o.push(entree("current_name", Valeur::Texte(nom.into())));
    }
    Valeur::Tableau("{sv}".into(), o)
}

/// Un filtre `(sa(us))` : son nom, et un motif par extension (`0` : un motif, pas un type MIME).
fn filtre(nom: &str, extensions: &[String]) -> Valeur {
    let mut motifs: Vec<String> = Vec::new();
    for e in extensions {
        let m = motif_sans_casse(e);
        if !motifs.contains(&m) {
            motifs.push(m);
        }
    }
    let regles = motifs
        .into_iter()
        .map(|m| Valeur::Struct(vec![Valeur::U32(0), Valeur::Texte(m)]))
        .collect();
    Valeur::Struct(vec![
        Valeur::Texte(nom.into()),
        Valeur::Tableau("(us)".into(), regles),
    ])
}

/// **`jpg` devient `*.[jJ][pP][gG]`** : les motifs du portail tiennent compte de la casse, et
/// `IMG_0001.JPG` comme `photo.Jpg` doivent paraître — un motif par extension, toutes les casses.
pub fn motif_sans_casse(extension: &str) -> String {
    let mut m = String::from("*.");
    for c in extension.chars() {
        let (bas, haut) = (c.to_lowercase(), c.to_uppercase());
        if bas.len() == 1 && haut.len() == 1 && c.to_lowercase().ne(c.to_uppercase()) {
            m.push('[');
            m.extend(bas);
            m.extend(haut);
            m.push(']');
        } else {
            m.push(c);
        }
    }
    m
}
