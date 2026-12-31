//! **MCP-VOIR — voir une photo** (fiche 179 : *« voir une photo : une
//! petite image envoyée à l'IA qui la demande »*). Une IA lisait le texte de ses notes, jamais ses
//! captures d'écran : un bogue montré en image lui restait invisible.
//!
//! La photo se lit, se réduit et s'encode **sur un fil à part**, qui répond lui-même à l'agent : la
//! boucle qui dessine n'attend jamais le décodage d'une photo de douze mégapixels. Elle se lit comme
//! le magasin la lit (`atelier::decoder` : tous les formats de Glucose, l'orientation comprise).
//!
//! **Sa taille** est celle qu'un modèle de Claude lit sans la réduire lui-même — au plus 1 568 px de
//! long et 1 568 jetons, une image coûtant ⌈l/28⌉ × ⌈h/28⌉ jetons (la documentation de la vision
//! de Claude, platform.claude.com/docs/en/build-with-claude/vision-coordinates, lue le 26/11 :
//! 1920×1080 y devient 1456×819) : au-delà, le modèle la réduit, et ce qu'on envoie en plus ne sert
//! à rien. Les modèles depuis Opus 4.7 lisent plus fin (2 576 px, 4 784 jetons), trois fois plus
//! cher : les jetons d'abord (sa priorité du 24/11), « cote » en demande une autre. **Sa forme** : JPEG, la plus légère à porter ; PNG si elle a de la
//! transparence, que le JPEG perdrait.

use crate::agents::json::Json;
use crate::agents::protocole::{self, Appel};
use crate::persist::objets::Objets;
use crate::persist::photo_cadree::{dans_le_cadre, en_jpeg};
use crate::portee::Portee;
use crate::renderer::photo::Pyramide;
use glucose_core::types::Recadrage;
use std::sync::{mpsc, Arc};
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

mod tableau;

/// Le côté d'un « patch » de la vision de Claude : une image coûte ⌈l/28⌉ × ⌈h/28⌉ jetons.
const PATCH: u32 = 28;
/// Le plus long côté qu'un modèle de Claude lit sans réduire l'image (le palier standard).
const COTE: u32 = 1568;
/// Les jetons qu'il lit sans la réduire.
const JETONS: u32 = 1568;
/// Le plus long côté que lit le modèle le plus fin : « cote » ne demande jamais plus.
const COTE_FIN: u32 = 2576;
/// La qualité d'un JPEG envoyé : celle de l'encodeur par défaut.
const QUALITE: u8 = 75;
const TROP_GRANDE: &str = "cette image est trop grande pour la mémoire qui reste à cet appareil";

/// **La taille à envoyer**, proportions gardées, jamais plus grande que la photo : par défaut la
/// plus grande que Claude lit sans la réduire ; avec `cote`, le plus long côté demandé, jusqu'à
/// [`COTE_FIN`].
pub fn taille_pour((l, h): (u32, u32), cote: Option<u32>) -> (u32, u32) {
    let (l, h) = (l.max(1), h.max(1));
    let grand = l.max(h);
    let mut cote_voulu = cote.unwrap_or(COTE).clamp(1, grand.min(COTE_FIN));
    let taille = |c: u32| {
        let k = f64::from(c) / f64::from(grand);
        let mesure = |x: u32| ((f64::from(x) * k).round() as u32).max(1);
        (mesure(l), mesure(h))
    };
    let jetons = |(a, b): (u32, u32)| a.div_ceil(PATCH) * b.div_ceil(PATCH);
    while cote.is_none() && cote_voulu > 1 && jetons(taille(cote_voulu)) > JETONS {
        cote_voulu -= 1;
    }
    taille(cote_voulu)
}

/// **Ce qu'une IA voit de cette photo** — ce que son cadre en montre, comme à l'écran — : ce qu'elle est (sa taille
/// envoyée, sa taille vraie), ses octets et leur type.
pub fn image_pour_une_ia(
    (src, cadre): (&str, Recadrage),
    objets: &Objets,
    cote: Option<u32>,
) -> Result<(Json, Vec<u8>, &'static str), String> {
    use crate::renderer::atelier::{self, admission::Refus};
    let porte = atelier::admission::de_la_machine();
    let video = atelier::est_une_video(src, Some(objets));
    let pyramide = match video {
        true => atelier::par_son_image_fixe(src, Some(objets), porte).ok_or(Refus::Illisible),
        false => atelier::decoder(src, Some(objets), porte),
    }
    .map_err(|refus| match refus {
        Refus::TropGrande(_) => TROP_GRANDE.into(),
        Refus::Illisible => pourquoi_illisible(src, objets, video),
    })?;
    let (nl, nh) = pyramide.dimensions_natives();
    let vu = |cote: u32, part: f64| ((f64::from(cote) * part).round() as u32).max(1);
    let (nl, nh) = (
        vu(nl, cadre.largeur_visible()),
        vu(nh, cadre.hauteur_visible()),
    );
    let (l, h) = taille_pour((nl, nh), cote);
    let reduite = reduire((&pyramide, cadre), (l, h)).ok_or("cette photo ne se réduit pas")?;
    let (octets, sorte) =
        encoder(&reduite, pyramide.opaque()).ok_or("cette photo ne s'encode pas")?;
    let n = |x: u32| Json::Nombre(f64::from(x));
    let mut dit = vec![
        ("largeur", n(l)),
        ("hauteur", n(h)),
        ("native", Json::Liste(vec![n(nl), n(nh)])),
        ("type", Json::from(sorte)),
    ];
    if video {
        dit.push(("video", Json::from("ceci est sa première image")));
    }
    if !cadre.est_entier() {
        dit.push(("recadree", Json::from("ceci est ce que son cadre montre")));
    }
    Ok((Json::objet(dit), octets, sorte))
}

/// **Pourquoi elle ne se voit pas** (🐞 233) : ses octets manquent sur cet appareil, ou ils y sont et
/// ne se décodent pas. Les deux dits d'une seule phrase, une vidéo d'un téléphone, arrivée
/// entière, passait pour une photo perdue.
fn pourquoi_illisible(src: &str, objets: &Objets, video: bool) -> String {
    let Some(octets) = objets.lire(src).map(|o| o.len()) else {
        return "ses octets ne sont pas sur cet appareil : son fichier manque, ou ils ne sont pas \
                encore arrivés"
            .into();
    };
    match video {
        true => format!(
            "c'est une vidéo, là en entier ({octets} octets), mais cet appareil ne sait pas en lire \
             la première image"
        ),
        false => format!(
            "ses octets sont là ({octets}), mais Glucose ne sait pas les décoder en image"
        ),
    }
}

/// Réduite à `(l, h)` depuis le plus petit niveau de la pyramide qui la couvre : moins de pixels à
/// lire, et pas de crénelage. Recadrée, ce que son cadre en montre.
fn reduire((pyramide, cadre): (&Pyramide, Recadrage), (l, h): (u32, u32)) -> Option<Pixmap> {
    let vue;
    let source = if cadre.est_entier() {
        pyramide.meilleur_pour(l as f32)?.1
    } else {
        vue = dans_le_cadre(pyramide, cadre, l as f32 / cadre.largeur_visible() as f32)?.0;
        vue.as_ref()
    };
    let mut cible = Pixmap::new(l, h)?;
    let (sl, sh) = (source.width() as f32, source.height() as f32);
    let echelle = Transform::from_scale(l as f32 / sl, h as f32 / sh);
    let peinture = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    cible.poser((0, 0), source, &peinture, echelle);
    Some(cible)
}

/// JPEG pour une photo opaque, PNG pour une qui a de la transparence.
fn encoder(pixmap: &Pixmap, opaque: bool) -> Option<(Vec<u8>, &'static str)> {
    if !opaque {
        return Some((pixmap.encode_png().ok()?, "image/png"));
    }
    Some((en_jpeg(pixmap, QUALITE)?, "image/jpeg"))
}

/// Ce qu'une IA branchée sur une seule membrane lit d'une photo qu'on ne peut pas lui montrer.
const NE_SE_VOIT_PAS: &str = "cette photo ne se voit pas pour l'instant";

/// **Voit à part** : lit, réduit et encode sur un fil, qui répond lui-même à l'agent. Sans fil
/// possible, l'agent l'apprend tout de suite.
pub fn voir_a_part(
    appel: Appel,
    reponse: mpsc::Sender<String>,
    (id, src, cadre): Photo,
    objets: Arc<Objets>,
    cote: Option<u32>,
) {
    let (appel_du_fil, reponse_du_fil) = (appel.clone(), reponse.clone());
    let fil = std::thread::Builder::new()
        .name("glucose-voir".into())
        .spawn(move || {
            let texte = match image_pour_une_ia((&src, cadre), &objets, cote) {
                Ok((mut dit, octets, sorte)) => {
                    if let Json::Objet(champs) = &mut dit {
                        champs.insert(0, ("id".to_string(), Json::from(id.as_str())));
                    }
                    protocole::reponse_d_image(&appel_du_fil, &dit, &octets, sorte)
                }
                Err(e) => {
                    // La raison parle du fichier et de cet appareil : dans une seule membrane, elle se tait.
                    let dit = if appel_du_fil.portee.membrane {
                        NE_SE_VOIT_PAS.into()
                    } else {
                        e
                    };
                    protocole::reponse_d_outil(&appel_du_fil, Err(dit))
                }
            };
            let _ = reponse_du_fil.send(texte);
        });
    if let Err(e) = fil {
        let issue = Err(format!(
            "Glucose n'a pas pu ouvrir un fil pour lire la photo : {e}"
        ));
        let _ = reponse.send(protocole::reponse_d_outil(&appel, issue));
    }
}

/// Une photo à montrer : l'identifiant que l'appel lui donne, l'adresse de ses octets, et son cadre.
pub(crate) type Photo = (String, String, Recadrage);

/// **La photo qu'un appel demande à voir**, et le côté voulu. `adresse` rend celle des octets d'un nœud
/// et son cadre, sur le tableau que l'appel nomme.
pub(super) fn photo_demandee(
    a: &Json,
    adresse: impl Fn(Option<&str>, &str) -> Option<(String, Recadrage)>,
) -> Result<(Photo, Option<u32>), String> {
    let texte = |cle| a.get(cle).and_then(Json::as_str);
    let id = texte("id").ok_or("l'argument « id » nomme la photo à voir")?;
    let (src, cadre) = adresse(texte("tableau"), id)
        .filter(|(s, _)| !s.is_empty())
        .ok_or_else(|| format!("« {id} » n'est pas une photo ici"))?;
    Ok(((id.to_string(), src, cadre), cote_voulu(a)))
}

/// Le plus long côté que l'appel demande, en pixels.
fn cote_voulu(a: &Json) -> Option<u32> {
    (a.get("cote").and_then(Json::as_f64))
        .filter(|c| c.is_finite() && *c >= 1.0)
        .map(|c| c as u32)
}

impl crate::app::GlucoseApp {
    /// **Ce qui se lit ou se calcule sur un fil**, qui répond lui-même : une photo (MCP-VOIR), les gestes d'un nœud, un
    /// rangement (ORDRE-2). **Et ce qui attend** : du neuf (MCP-ATTENDRE). Rend la demande si elle se sert tout de suite.
    pub(crate) fn servir_a_part(
        &mut self,
        d: crate::agents::Demande,
    ) -> Option<crate::agents::Demande> {
        match d.appel.nom.as_str() {
            "glucose_voir" if d.appel.arguments.get("id").is_none() => self.montrer_un_tableau(d),
            "glucose_voir" => self.voir_pour_un_agent(d),
            "glucose_histoire" if d.appel.arguments.get("noeud").is_some() => {
                self.un_noeud_pour_un_agent(d);
            }
            "glucose_mettre_en_ordre" => self.ordre_pour_un_agent(d),
            "glucose_quoi_de_neuf" if d.appel.arguments.get("attendre").is_some() => {
                self.attendre_du_neuf(d);
            }
            _ => return Some(d),
        }
        None
    }

    /// **Une IA demande à voir une photo** : le nœud se trouve ici, dans la boucle ; la photo se
    /// lit sur un fil, qui répond.
    pub(crate) fn voir_pour_un_agent(&mut self, d: crate::agents::Demande) {
        let adresse = |tableau: Option<&str>, id: &str| {
            let tableau = tableau.unwrap_or(self.store.active_board_id());
            let photo = self.store.image(tableau, id)?;
            Some((photo.src.clone()?, photo.crop))
        };
        match photo_demandee(&d.appel.arguments, adresse) {
            Ok(photo) => self.montrer_a_part(d, photo),
            Err(e) => drop(d.reponse.send(protocole::reponse_d_outil(&d.appel, Err(e)))),
        }
    }

    /// Lit cette photo sur un fil, qui répond.
    pub(crate) fn montrer_a_part(
        &self,
        d: crate::agents::Demande,
        (photo, cote): (Photo, Option<u32>),
    ) {
        let objets = Arc::clone(&self.disque.objets);
        voir_a_part(d.appel, d.reponse, photo, objets, cote);
    }
}

#[cfg(test)]
mod tests;
