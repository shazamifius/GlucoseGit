//! Une photo qui part ne dit que son image (🐞 323). Chaque chose à cacher porte `SECRET` : on la cherche octet pour octet.

use super::*;

/// Une valeur d'EXIF : son numéro, son genre, combien, ses octets.
type Ligne = (u16, u16, u32, Vec<u8>);

fn texte(numero: u16, t: &str) -> Ligne {
    let mut o = t.as_bytes().to_vec();
    o.push(0);
    (numero, 2, o.len() as u32, o)
}

/// Un EXIF qui dit où, qui, avec quoi, dans l'ordre d'octets voulu.
fn un_exif(gros: bool) -> Vec<u8> {
    let deux = |n: u16| {
        if gros {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        }
    };
    let quatre = |n: u32| {
        if gros {
            n.to_be_bytes()
        } else {
            n.to_le_bytes()
        }
    };
    let liste = |lignes: &[Ligne], ou: usize| {
        let mut sorti = deux(lignes.len() as u16).to_vec();
        let (ailleurs, mut suite) = (ou + 2 + 12 * lignes.len() + 4, Vec::<u8>::new());
        for (numero, genre, combien, o) in lignes {
            sorti.extend(deux(*numero));
            sorti.extend(deux(*genre));
            sorti.extend(quatre(*combien));
            if o.len() <= 4 {
                sorti.extend(o);
                sorti.resize(sorti.len() + 4 - o.len(), 0);
            } else {
                sorti.extend(quatre((ailleurs + suite.len()) as u32));
                suite.extend(o);
            }
        }
        sorti.extend([0; 4]);
        sorti.extend(suite);
        sorti
    };
    let image = |prise: usize, lieu: usize| {
        vec![
            texte(0x010E, "SECRET description"),
            texte(0x010F, "Marque"),
            texte(0x0110, "Modele"),
            (0x0112, 3, 1, deux(6).to_vec()),
            texte(0x013B, "SECRET auteur"),
            texte(0x013C, "SECRET telephone de"),
            texte(0x8298, "(c) Lea, tous droits"),
            (0x8769, 4, 1, quatre(prise as u32).to_vec()),
            (0x8825, 4, 1, quatre(lieu as u32).to_vec()),
            (0x9C9D, 1, 14, b"SECRET windows".to_vec()),
        ]
    };
    let prise = [
        (0x829A, 5, 1, [quatre(1), quatre(125)].concat()),
        texte(0x9003, "2026:12:24 21:00:00"),
        (0x927C, 7, 15, b"SECRET fabricant".to_vec()),
        texte(0xA430, "SECRET proprietaire"),
        texte(0xA431, "SECRET serie"),
        texte(0xA434, "Objectif 24mm"),
        texte(0xA435, "SECRET objectif"),
    ];
    let lieu = [(2, 5, 1, b"SECRET48".to_vec()), texte(0x1D, "SECRET jour")];
    let ou = 8 + liste(&image(0, 0), 8).len();
    let la = ou + liste(&prise, ou).len();
    let mut tout = if gros { b"MM\0*" } else { b"II*\0" }.to_vec();
    tout.extend(quatre(8));
    tout.extend(liste(&image(ou, la), 8));
    tout.extend(liste(&prise, ou));
    tout.extend(liste(&lieu, la));
    tout.extend(b"SECRET vignette");
    tout
}

const UN_XMP: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
     xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" \
     xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:creator>SECRET</dc:creator><dc:rights>\
     <rdf:Alt><rdf:li>(c) Lea en XMP</rdf:li></rdf:Alt></dc:rights><exif:GPS>SECRET</exif:GPS>\
     </rdf:Description></rdf:RDF></x:xmpmeta>";

fn fiche(livre: u8, numero: u8, t: &[u8]) -> Vec<u8> {
    [&[0x1C, livre, numero, 0, t.len() as u8], t].concat()
}

fn ressource(numero: u16, nom: &str, corps: &[u8]) -> Vec<u8> {
    let mut o = b"8BIM".to_vec();
    o.extend(numero.to_be_bytes());
    o.push(nom.len() as u8);
    o.extend(nom.as_bytes());
    o.resize(o.len().next_multiple_of(2), 0);
    o.extend((corps.len() as u32).to_be_bytes());
    o.extend(corps);
    o.resize(o.len().next_multiple_of(2), 0);
    o
}

fn segment(marque: u8, corps: &[u8]) -> Vec<u8> {
    let l = (corps.len() as u16 + 2).to_be_bytes();
    [&[0xFF, marque], &l[..], corps].concat()
}

const DES_POINTS: &[u8] = &[1, 2, 0xFF, 0x00, 3, 0xFF, 0xD0, 4, 5];

fn un_jpeg(gros: bool) -> Vec<u8> {
    let presse = [
        ressource(0x03ED, "nom", b"SECRET1"),
        ressource(
            0x0404,
            "",
            &[
                fiche(1, 90, b"\x1b%G"),
                fiche(2, 80, b"SECRET auteur"),
                fiche(2, 116, b"(c) Lea en presse"),
                fiche(2, 90, b"SECRET ville"),
            ]
            .concat(),
        ),
    ];
    let vignette = [&b"JFIF\0\x01\x02\x01\0\x48\0\x48\x02\x01"[..], b"SECRET"].concat();
    [
        vec![0xFF, 0xD8],
        segment(0xE0, &vignette),
        segment(0xE1, &[b"Exif\0\0", &un_exif(gros)[..]].concat()),
        segment(
            0xE1,
            &[b"http://ns.adobe.com/xap/1.0/\0", UN_XMP.as_bytes()].concat(),
        ),
        segment(0xE1, b"http://ns.adobe.com/xmp/extension/\0SECRET"),
        segment(0xE2, b"ICC_PROFILE\0\x01\x01couleurs"),
        segment(0xE2, b"MPF\0SECRET"),
        segment(0xEB, b"JP SECRET"),
        segment(0xED, &[b"Photoshop 3.0\0", &presse.concat()[..]].concat()),
        segment(0xEE, b"Adobe\0d\0\0\0\0\x01"),
        segment(0xFE, b"SECRET commentaire"),
        segment(0xDB, b"une table"),
        segment(0xDA, b"debut"),
        DES_POINTS.to_vec(),
        segment(0xC4, b"une autre"),
        segment(0xDA, b"suite"),
        DES_POINTS.to_vec(),
        vec![0xFF, 0xD9],
        b"\xFF\xD8\xFF\xE1SECRET, une seconde image".to_vec(),
    ]
    .concat()
}

fn morceau(nom: &[u8; 4], corps: &[u8]) -> Vec<u8> {
    let dit = [&nom[..], corps].concat();
    [
        &(corps.len() as u32).to_be_bytes()[..],
        &dit,
        &png::somme(&dit).to_be_bytes(),
    ]
    .concat()
}

fn un_png() -> Vec<u8> {
    [
        png::SIGNATURE.to_vec(),
        morceau(b"IHDR", b"treize octets"),
        morceau(b"iCCP", b"couleurs"),
        morceau(b"eXIf", &un_exif(true)),
        morceau(b"tEXt", b"Author\0SECRET"),
        morceau(b"tEXt", b"Copyright\0(c) Lea en PNG"),
        morceau(b"zTXt", b"Raw profile type exif\0\0SECRET"),
        morceau(
            b"iTXt",
            &[b"XML:com.adobe.xmp\0\0\0\0\0", UN_XMP.as_bytes()].concat(),
        ),
        morceau(b"tIME", b"SECRET!"),
        morceau(b"IDAT", b"les points"),
        morceau(b"IEND", b""),
        b"SECRET apres la fin".to_vec(),
    ]
    .concat()
}

fn boite(nom: &[u8; 4], corps: &[u8]) -> Vec<u8> {
    let mut o = [nom, &(corps.len() as u32).to_le_bytes()[..], corps].concat();
    o.resize(o.len().next_multiple_of(2), 0);
    o
}

fn un_webp() -> Vec<u8> {
    let dedans = [
        b"WEBP".to_vec(),
        boite(b"VP8X", &[0x2C, 0, 0, 0, 7, 0, 0, 7, 0, 0]),
        boite(b"ICCP", b"couleurs, impair"),
        boite(b"VP8L", b"les points"),
        boite(b"EXIF", &[b"Exif\0\0", &un_exif(false)[..]].concat()),
        boite(b"XMP ", UN_XMP.as_bytes()),
        boite(b"SEUL", b"SECRET"),
    ]
    .concat();
    [b"RIFF", &(dedans.len() as u32).to_le_bytes()[..], &dedans].concat()
}

fn a(o: &[u8], quoi: &str) -> bool {
    trouver(o, quoi.as_bytes()).is_some()
}

/// Ce que l'EXIF garde, et rien de plus : la même chose dans les deux ordres d'octets, et il se relit.
#[test]
fn discret_323_l_exif_ne_garde_que_ce_qu_on_connait() {
    for gros in [false, true] {
        let avant = un_exif(gros);
        assert_eq!(avant.windows(6).filter(|f| f == b"SECRET").count(), 11);
        let apres = exif::alleger(&avant).expect("il a de quoi garder");
        assert!(!a(&apres, "SECRET"), "{gros}");
        for garde in [
            "Marque",
            "Modele",
            "(c) Lea, tous",
            "2026:12:24",
            "Objectif 24mm",
        ] {
            assert!(a(&apres, garde), "{gros} : {garde}");
        }
        assert_eq!(exif::alleger(&apres).as_ref(), Some(&apres), "déjà réduit");
        // Le sens de l'image, à sa ligne : la troisième des cinq.
        let sens: [u8; 12] = match gros {
            true => [1, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0],
            false => [0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0],
        };
        assert_eq!(apres[8 + 2 + 24..][..12], sens);
    }
}

#[test]
fn discret_323_un_jpeg_garde_son_image_et_son_copyright() {
    for gros in [false, true] {
        let apres = alleger(&un_jpeg(gros)).unwrap();
        assert!(!a(&apres, "SECRET"));
        for garde in ["(c) Lea, tous", "(c) Lea en XMP", "(c) Lea en presse"] {
            assert!(a(&apres, garde), "{garde}");
        }
        let image = [
            segment(0xEE, b"Adobe\0d\0\0\0\0\x01"),
            segment(0xDB, b"une table"),
            segment(0xDA, b"debut"),
            DES_POINTS.to_vec(),
            segment(0xC4, b"une autre"),
            segment(0xDA, b"suite"),
            DES_POINTS.to_vec(),
            vec![0xFF, 0xD9],
        ];
        assert!(apres.ends_with(&image.concat()), "l'image, intacte");
        assert!(a(&apres, "couleurs"));
        assert!(apres[2..].starts_with(&segment(0xE0, b"JFIF\0\x01\x02\x01\0\x48\0\x48\0\0")));
        assert_eq!(alleger(&apres).as_ref(), Some(&apres), "déjà léger");
    }
}

#[test]
fn discret_323_un_png_garde_son_image_et_son_copyright() {
    let apres = alleger(&un_png()).unwrap();
    assert!(!a(&apres, "SECRET"));
    for garde in [
        "(c) Lea, tous",
        "(c) Lea en PNG",
        "(c) Lea en XMP",
        "couleurs",
    ] {
        assert!(a(&apres, garde), "{garde}");
    }
    let image = [morceau(b"IDAT", b"les points"), morceau(b"IEND", b"")];
    assert!(apres.ends_with(&image.concat()));
    assert_eq!(alleger(&apres).as_ref(), Some(&apres), "déjà léger");
    // La somme que PNG donne en exemple, celle de sa fin.
    assert_eq!(png::somme(b"IEND"), 0xAE42_6082);
}

#[test]
fn discret_323_un_webp_garde_son_image_et_son_copyright() {
    let apres = alleger(&un_webp()).unwrap();
    assert!(!a(&apres, "SECRET"));
    for garde in ["(c) Lea, tous", "(c) Lea en XMP", "couleurs", "les points"] {
        assert!(a(&apres, garde), "{garde}");
    }
    assert_eq!(apres[4..8], ((apres.len() - 8) as u32).to_le_bytes());
    assert_eq!(apres[20], 0x2C, "il porte encore les deux");
    assert_eq!(alleger(&apres).as_ref(), Some(&apres), "déjà léger");
    // Sans rien à garder, l'enveloppe ne promet plus rien.
    let nu = [
        b"WEBP".to_vec(),
        boite(b"VP8X", &[0x2C, 0, 0, 0, 7, 0, 0, 7, 0, 0]),
        boite(b"EXIF", b"SECRET"),
        boite(b"XMP ", b"SECRET"),
    ];
    let apres = alleger(&[b"RIFF\0\0\0\0", &nu.concat()[..]].concat()).unwrap();
    assert_eq!(apres[20], 0x20);
    assert!(!a(&apres, "EXIF") && !a(&apres, "XMP "));
}

/// Un EXIF qui se mord la queue, qui ment sur ses longueurs ou ses places, ou qui n'en est pas un : il ne part pas.
#[test]
fn discret_323_un_exif_qui_ment_ne_part_pas() {
    let quatre = |n: u32| n.to_le_bytes();
    let ligne = |numero: u16, genre: u16, n: u32, v: u32| {
        [
            &numero.to_le_bytes()[..],
            &genre.to_le_bytes(),
            &quatre(n),
            &quatre(v),
        ]
        .concat()
    };
    let un = |ou: u32, combien: u16, lignes: &[Vec<u8>]| {
        [
            b"II*\0",
            &quatre(ou)[..],
            &combien.to_le_bytes(),
            &lignes.concat(),
        ]
        .concat()
    };
    for (quoi, exif) in [
        ("vide", vec![]),
        ("pas un EXIF", b"SECRET SECRET".to_vec()),
        (
            "sa liste au-delà",
            un(u32::MAX, 1, &[ligne(0x0112, 3, 1, 6)]),
        ),
        ("un texte au-delà", un(8, 1, &[ligne(0x010F, 2, 60, 9999)])),
        (
            "un texte sans fin",
            un(8, 1, &[ligne(0x010F, 2, u32::MAX, 8)]),
        ),
        (
            "une fraction sans fin",
            un(8, 1, &[ligne(0x010F, 5, u32::MAX, 8)]),
        ),
        ("un genre inconnu", un(8, 1, &[ligne(0x0112, 99, 1, 6)])),
        ("une boucle", un(8, 1, &[ligne(0x8769, 4, 1, 8)])),
    ] {
        assert_eq!(exif::alleger(&exif), None, "{quoi}");
        let jpeg = [
            &[0xFF, 0xD8][..],
            &segment(0xE1, &[b"Exif\0\0", &exif[..]].concat()),
        ];
        assert_eq!(
            alleger(&jpeg.concat()),
            Some(vec![0xFF, 0xD8, 0xFF, 0xD9]),
            "{quoi}"
        );
    }
    // Il annonce mille lignes et en a une : elle se lit.
    let court = exif::alleger(&un(8, 1000, &[ligne(0x0112, 3, 1, 6)])).unwrap();
    assert_eq!(court, un(8, 1, &[ligne(0x0112, 3, 1, 6), vec![0; 4]]));
}

/// **Coupée n'importe où, une photo ne laisse passer aucun secret** ; ses points déjà arrivés restent.
#[test]
fn discret_323_coupee_n_importe_ou_elle_ne_dit_rien() {
    for entiere in [un_jpeg(false), un_png(), un_webp()] {
        for fin in 12..entiere.len() {
            if let Some(o) = alleger(&entiere[..fin]) {
                assert!(!a(&o, "SECRET"), "coupée à {fin}");
            }
        }
    }
    let sans_fin = [&[0xFF, 0xD8][..], &segment(0xDA, b"debut"), DES_POINTS].concat();
    let finie = [&sans_fin[..], &[0xFF, 0xD9]].concat();
    assert_eq!(alleger(&sans_fin), Some(finie));
}

/// Un copyright démesuré ne part pas, et ce qu'on ne connaît pas se dit.
#[test]
fn discret_323_ce_qu_on_ne_sait_pas_lire_se_dit() {
    assert_eq!(alleger(b"GIF89a"), None);
    assert_eq!(alleger(b""), None);
    let long = format!("<dc:rights>{}</dc:rights>", "x".repeat(AU_PLUS));
    assert_eq!(droits(long.as_bytes()), None);
    assert_eq!(droits(b"</dc:rights><dc:rights>"), None);
}
