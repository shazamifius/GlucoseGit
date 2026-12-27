//! **La vie d'un ouvrier de l'atelier** : prendre le plus urgent, le faire, le rendre — et ce
//! qu'il sait faire d'une image (la lire, l'encoder). Sorti d'`atelier.rs`, qui touchait son
//! plafond de 600 lignes (fiche 159).

use super::admission::{self, Refus};
use super::{apercu, Commandes, Deplacement, Fait, Partis, Sorte, Travail};
use crate::renderer::photo::lignes::Photo;
use crate::renderer::photo::{Pyramide, Retour};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::Sender;
use std::time::Instant;

/// La vie d'un ouvrier : prendre le plus urgent, le faire, le rendre — jusqu'à la fermeture.
pub(super) fn ouvrier(commandes: &Commandes, retour: &Sender<Fait>, partis: &Partis) {
    // Le cœur « laissé au fil qui dessine » ne lui est réservé par rien : il faut le lui
    // céder (CEDER-1).
    crate::plateforme::priorite::ceder_au_fil_qui_dessine();
    while let Some(travail) = attendre(commandes) {
        let fait = match travail {
            Travail::Decoder(src, apercus, objets) => decoder_la_demande(src, apercus, objets),
            Travail::Adopter(src, rgba, (l, h), parole) => {
                let debut = Instant::now();
                // Encodé en mémoire et **promis** : le scribe l'attend, aucun fichier ne passe
                // entre eux. Un fichier écrit ici, puis relu, s'est scellé vide le 28/09
                // (COLLER-2) ; une promesse ne se lit qu'entière.
                let tenue = encoder_en_png(&rgba, (l, h)).map(|png| parole.tenir(png));
                let pyramide = tenue
                    .and_then(|()| Pyramide::depuis_rgba(l, h, &rgba))
                    .ok_or(Refus::Illisible);
                Fait::Decodee((src, pyramide, debut.elapsed(), Sorte::Fixe))
            }
            Travail::Ecrire(src, dossier, a, empreinte) => {
                // Un aperçu qui ne s'écrit pas n'est qu'un aperçu de moins : la source reste.
                // Un aperçu déjà là et qui se lit n'est pas réécrit : son nom dit la source
                // telle qu'elle est. Un aperçu abîmé, lui, se refait — sans quoi il resterait
                // muet pour toujours.
                let chemin = apercu::chemin(&dossier, &src, empreinte)
                    .filter(|c| !c.exists() || apercu::lire(c).is_none());
                if let Some(chemin) = chemin {
                    let _ = apercu::ecrire(&chemin, &a);
                }
                partis.ecritures.fetch_sub(1, Relaxed);
                continue;
            }
            Travail::Jeter(ce_qui_part, octets) => {
                drop(ce_qui_part);
                partis.octets.fetch_sub(octets, Relaxed);
                partis.jets.fetch_sub(1, Relaxed);
                continue;
            }
            Travail::Deplacer(d) => Fait::Deplace(Deplacement {
                src: d.src,
                generation: d.generation,
                rang: d.rang,
                charge: d.charge.accomplir(),
            }),
        };
        // Un niveau offert ne montre rien de neuf : il attendra l'image suivante.
        let a_montrer =
            !matches!(&fait, Fait::Deplace(d) if matches!(d.charge, Retour::Offerts(_)));
        if retour.send(fait).is_err() {
            return;
        }
        if a_montrer {
            commandes.annonce.dire();
        }
    }
}

/// Le prochain travail, en dormant tant qu'il n'y en a pas ; `None` à la fermeture.
fn attendre(commandes: &Commandes) -> Option<Travail> {
    let mut files = commandes.files.lock().ok()?;
    loop {
        if files.fermee {
            return None;
        }
        if let Some(travail) = files.prochain() {
            return Some(travail);
        }
        files = commandes.reveil.wait(files).ok()?;
    }
}

/// **Une demande de décodage** : l'aperçu s'il est permis, sinon l'image entière.
fn decoder_la_demande(
    src: String,
    apercus: Option<std::sync::Arc<std::path::Path>>,
    objets: Option<std::sync::Arc<crate::persist::objets::Objets>>,
) -> Fait {
    // Le temps que ce fichier a coûté est ce que sa reconstruction coûterait :
    // c'est exactement son utilité dans un cache, et elle se mesure ici plutôt
    // que de s'estimer ailleurs (ADAPT-1). Un aperçu coûte peu : l'image qui en
    // naît se rend la première si la mémoire manque, et c'est juste.
    //
    // Un aperçu n'est permis qu'à la première demande (`apercus`), jamais à un
    // redécodage : celui du disque, sinon la vignette d'une photo d'iPhone (HEIC-3).
    // 🐞 98 : des octets promis (une image collée, que l'atelier de l'écran encode)
    // s'attendent ici, sur le fil de l'ouvrier. La bande, qui a son atelier, les lisait
    // avant qu'ils soient tenus, et une image ratée ne se redemande pas. Aucun
    // interblocage : chaque atelier a ses ouvriers, et aucun ne décode ce qu'il est
    // encore à tenir (`en_cours`) ; abandonnée, la promesse rend la main.
    if let Some(o) = objets.as_deref() {
        o.attendre_sa_promesse(&src);
    }
    let debut = Instant::now();
    let empreinte = objets.as_deref().and_then(|o| o.empreinte(&src));
    let permis = apercus.is_some();
    // Une vidéo (VIDEO-1) : son image fixe est sa première image, que son aperçu
    // garde ensuite comme celui d'une photo.
    let video = est_une_video(&src, objets.as_deref());
    let porte = admission::de_la_machine();
    // Sans empreinte, un aperçu se nomme par son fichier : il en faut un d'ici.
    let nommable =
        empreinte.is_some() || objets.as_deref().is_none_or(|o| o.fichier(&src).is_some());
    let pyramide = apercus
        .filter(|_| nommable)
        .and_then(|d| apercu::lire(&apercu::chemin(&d, &src, empreinte)?))
        .or_else(|| permis.then(|| par_sa_vignette(&src, objets.as_deref()))?)
        .and_then(Pyramide::depuis_apercu)
        .map_or_else(
            || match video {
                true => par_son_image_fixe(&src, objets.as_deref(), porte).ok_or(Refus::Illisible),
                false => decoder(&src, objets.as_deref(), porte),
            },
            Ok,
        );
    let sorte = if video {
        Sorte::Video
    } else if est_anime(&src, objets.as_deref()) {
        Sorte::Animee
    } else {
        Sorte::Fixe
    };
    Fait::Decodee((src, pyramide, debut.elapsed(), sorte))
}

/// Lit une image et la rend prête à poser : décodée, prémultipliée, et réduite.
///
/// Les octets viennent du registre des objets — le document pour une image scellée, le
/// fichier d'origine sinon (HISTOIRE-1). Le format se reconnaît à la **signature** des
/// octets, jamais à une extension : une clé du document n'en a pas.
///
/// **Deux règles de la mémoire** (MEMOIRE-3, fiche 66). Le décodage n'entre qu'admis : ce que
/// les décodages en vol tiendront ne dépasse jamais la moitié de ce que la machine laisse — son
/// pic se lit dans l'en-tête, avant de décoder ([`admission`]). Et il écrit directement dans la
/// page du niveau natif ([`Pyramide::depuis_le_decodeur`]) : ni l'image décodée à part, ni sa
/// copie en RGBA, deux copies pleine taille de moins — seize bits compris, par un tampon brut
/// qui se refuse proprement (le fuzz, fiche 393).
pub(crate) fn decoder(
    src: &str,
    objets: Option<&crate::persist::objets::Objets>,
    porte: &admission::Admission,
) -> Result<Pyramide, Refus> {
    let octets = match objets {
        Some(o) => o.lire(src),
        None => std::fs::read(src).ok(),
    };
    decoder_les_octets(&octets.ok_or(Refus::Illisible)?, porte)
}

/// **Ces octets, décodés en photo** — d'où qu'ils viennent : un fichier, un document, un autre
/// appareil. Public pour le fuzz (`fuzz/cibles/image.rs`, decisions/28) : des octets qu'on ne
/// choisit pas ne doivent jamais faire tomber Glucose.
///
/// Un JPEG ordinaire et un PNG se lisent au fil de leurs lignes, au premier étage qui tient
/// (LIGNES-1) ; les autres, en entier ou pas du tout.
pub fn decoder_les_octets(octets: &[u8], porte: &admission::Admission) -> Result<Pyramide, Refus> {
    use image::ImageDecoder;
    let lecteur = image::ImageReader::new(std::io::Cursor::new(octets))
        .with_guessed_format()
        .map_err(|_| Refus::Illisible)?;
    let format = lecteur.format();
    let porte_ses_points = |taille| {
        let vide = format == Some(image::ImageFormat::Jpeg)
            && !admission::porte_ses_carres(octets, taille);
        (!vide).then_some(()).ok_or(Refus::Illisible)
    };
    let encodes = octets.len() as u64;
    if let Some(photo) = Photo::ouvrir(octets, format) {
        porte_ses_points(photo.dimensions())?;
        let pics: Vec<u64> = (0..=photo.sommet())
            // Deux fois ses octets : un JPEG coupé se relit d'une copie.
            .map(|rang| photo.pic(rang).saturating_add(encodes.saturating_mul(2)))
            .collect();
        return porte.au_premier_etage(&pics, |rang, au_dessus| {
            Some(photo.pyramide(rang)?.commencee_a(rang, au_dessus))
        });
    }
    let decodeur = lecteur.into_decoder().map_err(|_| Refus::Illisible)?;
    porte_ses_points(decodeur.dimensions())?;
    let pic = pic_en_entier(&decodeur, encodes);
    porte.au_premier_etage(&[pic], |_, _| Pyramide::depuis_le_decodeur(decodeur))
}

/// Ce que cette image prendra au plus, décodée en entier.
fn pic_en_entier(decodeur: &impl image::ImageDecoder, encodes: u64) -> u64 {
    let (l, h) = decodeur.dimensions();
    // Sur seize bits, le tampon brut s'ajoute au pic : ses canaux de deux octets, par pixel.
    let brut = match Pyramide::forme_du_pixel(decodeur.color_type()) {
        Some((canaux, 2)) => (u64::from(l) * u64::from(h)).saturating_mul(canaux as u64 * 2),
        _ => 0,
    };
    admission::pic(encodes, (l, h)).saturating_add(brut)
}

/// Les pixels d'une image, encodés en PNG, en mémoire.
pub(crate) fn encoder_en_png(rgba: &[u8], (l, h): (u32, u32)) -> Option<Vec<u8>> {
    use image::ImageEncoder;
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(&mut png)
        .write_image(rgba, l, h, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(png)
}

/// **L'aperçu d'une photo d'iPhone par sa vignette** (HEIC-3, fiche 161 § 8) : son début dit si
/// c'est un HEIC ; une autre image n'est pas lue une fois de plus.
fn par_sa_vignette(
    src: &str,
    objets: Option<&crate::persist::objets::Objets>,
) -> Option<apercu::Apercu> {
    use crate::renderer::photo::heic;
    if !heic::est_heic(&debut(src, objets, 12)?) {
        return None;
    }
    let octets = match objets {
        Some(o) => o.lire(src)?,
        None => std::fs::read(src).ok()?,
    };
    heic::vignette::apercu(&octets)
}

/// Les `n` premiers octets d'une image — moins, si elle finit avant.
fn debut(src: &str, objets: Option<&crate::persist::objets::Objets>, n: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    match objets {
        Some(o) => o.debut(src, n),
        None => std::fs::File::open(src).ok().and_then(|f| {
            let mut debut = Vec::new();
            f.take(n as u64).read_to_end(&mut debut).ok()?;
            Some(debut)
        }),
    }
}

/// **Ces octets sont-ils une vidéo ?** À leur début seulement (VIDEO-1, fiche 169).
pub(crate) fn est_une_video(src: &str, objets: Option<&crate::persist::objets::Objets>) -> bool {
    use crate::renderer::video::signature;
    debut(src, objets, signature::LONGUEUR).is_some_and(|d| signature::est_video(&d))
}

/// **L'image fixe d'une vidéo**, en pyramide : sa première image, décodée par le système. La
/// pyramide entre par l'admission, comme un décodage ; le décodeur du système, lui, n'y passe
/// pas — il ne dit sa taille qu'en ayant décodé.
pub(crate) fn par_son_image_fixe(
    src: &str,
    objets: Option<&crate::persist::objets::Objets>,
    porte: &admission::Admission,
) -> Option<Pyramide> {
    let t = crate::renderer::video::image_fixe(src, objets)?;
    let pic = admission::pic((t.rgba.len()) as u64, (t.largeur, t.hauteur));
    porte.pendant(pic, || Pyramide::depuis_rgba(t.largeur, t.hauteur, &t.rgba))
}

/// **Cette image bouge-t-elle ?** Un GIF, un WebP ou un PNG animés, à leur signature : son début
/// seulement, autant qu'il en faut pour le dire (fiche 159 § 9) — une image rouverte vient de son
/// aperçu et ne passe jamais par le décodeur (GIF-2).
pub(super) fn est_anime(src: &str, objets: Option<&crate::persist::objets::Objets>) -> bool {
    let mut n = 64;
    loop {
        let Some(debut) = debut(src, objets, n) else {
            return false;
        };
        match crate::renderer::gif::signature::animee(&debut) {
            Ok(anime) => return anime,
            // Le fichier finit avant : il ne le dira pas.
            Err(_) if debut.len() < n => return false,
            Err(besoin) => n = besoin.max(n.saturating_mul(2)),
        }
    }
}
