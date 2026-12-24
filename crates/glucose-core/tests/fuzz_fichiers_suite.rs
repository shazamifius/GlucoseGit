//! **Le fuzz des fichiers lus** (le singe, après la synchronisation) : un fichier qu'on importe ou
//! qu'un autre appareil apporte vient d'un inconnu possible. Abîmé au hasard, il ne doit jamais
//! faire paniquer le lecteur. Les morceaux Automerge de Glucose Tauri gardent une somme de contrôle
//! **juste** : sans elle, elle arrêterait tout et les décodeurs ne seraient jamais atteints. Sans
//! dépendance et déterministe (xorshift à graine fixe) : un échec se rejoue à l'identique.

use glucose_core::hash::sha256;
use glucose_core::persist::{self, tauri};

/// **La graine d'un fuzz** : `fixe` dans la suite ; la nuit (`.github/workflows/fuzz.yml`), mêlée
/// à `FUZZ_GRAINE`, que la tâche écrit avant de tourner : un échec se rejoue à l'identique.
fn graine(fixe: u64) -> u64 {
    let tiree = std::env::var("FUZZ_GRAINE")
        .ok()
        .and_then(|g| g.parse::<u64>().ok());
    tiree.map_or(fixe, |g| (fixe ^ g).max(1))
}

/// **Le nombre de tours** : `n` dans la suite, `n × FUZZ_TOURS` la nuit.
fn tours(n: usize) -> usize {
    let fois = std::env::var("FUZZ_TOURS")
        .ok()
        .and_then(|t| t.parse::<usize>().ok());
    n * fois.unwrap_or(1)
}

struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn jusqu_a(&mut self, n: usize) -> usize {
        (self.suivant() % n.max(1) as u64) as usize
    }
}

fn abimer(h: &mut Hasard, mut o: Vec<u8>) -> Vec<u8> {
    for _ in 0..1 + h.jusqu_a(4) {
        let i = h.jusqu_a(o.len());
        match h.jusqu_a(5) {
            0 if !o.is_empty() => o[i] = h.suivant() as u8,
            1 if !o.is_empty() => o[i] ^= 1 << h.jusqu_a(8),
            2 => o.truncate(i),
            // Un entier démesuré là où l'on attendait une longueur ou un compte.
            3 => {
                let mut gros = vec![0xff; 8 + h.jusqu_a(2)];
                gros.push(0x01);
                o.splice(i..i, gros);
            }
            _ => {
                let n = h.jusqu_a(24);
                let ajout: Vec<u8> = (0..n).map(|_| h.suivant() as u8).collect();
                o.splice(i..i, ajout);
            }
        }
    }
    o
}

fn uleb(o: &mut Vec<u8>, mut v: u64) {
    loop {
        let octet = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            o.push(octet);
            return;
        }
        o.push(octet | 0x80);
    }
}

/// Un morceau Automerge bien emballé : signature, somme de contrôle juste, nature, contenu.
fn morceau(nature: u8, contenu: &[u8]) -> Vec<u8> {
    let mut couvert = vec![nature];
    uleb(&mut couvert, contenu.len() as u64);
    couvert.extend_from_slice(contenu);
    let mut o = tauri::automerge::MAGIE.to_vec();
    o.extend_from_slice(&sha256(&couvert)[..4]);
    o.extend(couvert);
    o
}

const COLONNES: [u64; 17] = [
    1, 2, 17, 19, 21, 33, 35, 52, 66, 86, 87, 112, 113, 115, 128, 129, 131,
];

/// Des colonnes au hasard, faites de petits nombres pour que les décodeurs aillent loin, et une
/// table qui ment parfois sur les longueurs.
fn colonnes(h: &mut Hasard) -> (Vec<u8>, Vec<u8>) {
    let mut table = Vec::new();
    let mut donnees = Vec::new();
    let n = h.jusqu_a(9);
    uleb(&mut table, n as u64);
    for _ in 0..n {
        let colonne: Vec<u8> = (0..h.jusqu_a(14))
            .map(|_| match h.jusqu_a(12) {
                0 => 0x7f,
                1 => 0x7e,
                2 => 0x00,
                _ => h.jusqu_a(9) as u8,
            })
            .collect();
        uleb(&mut table, COLONNES[h.jusqu_a(COLONNES.len())]);
        let dite = match h.jusqu_a(40) {
            0 => u64::MAX - h.jusqu_a(4) as u64,
            1 => h.jusqu_a(100) as u64,
            _ => colonne.len() as u64,
        };
        uleb(&mut table, dite);
        donnees.extend(colonne);
    }
    (table, donnees)
}

fn delta(h: &mut Hasard) -> Vec<u8> {
    let mut c = vec![0, 1, 0xab, 1];
    let depart = match h.jusqu_a(8) {
        0 => u64::MAX,
        _ => 1 + h.jusqu_a(50) as u64,
    };
    uleb(&mut c, depart);
    c.extend([0, 0, 0]);
    let (table, donnees) = colonnes(h);
    c.extend(table);
    c.extend(donnees);
    morceau(1, &c)
}

fn document(h: &mut Hasard) -> Vec<u8> {
    let mut c = vec![1, 1, 0xab, 0];
    let (changements, rien) = colonnes(h);
    let (ops, donnees) = colonnes(h);
    c.extend(changements);
    c.extend(ops);
    c.extend(rien);
    c.extend(donnees);
    morceau(0, &c)
}

#[test]
fn des_longueurs_de_colonnes_qui_debordent_sont_refusees() {
    // Deux longueurs dont la somme dépasse 64 bits.
    let mut c = vec![0, 0, 2];
    for _ in 0..2 {
        c.push(1);
        uleb(&mut c, u64::MAX);
    }
    c.push(0);
    assert!(tauri::lire(&morceau(0, &c)).is_err());
}

#[test]
fn un_compteur_pousse_au_dela_de_ses_64_bits_reste_a_sa_borne() {
    // Un delta de deux opérations : la clé « n » naît compteur au plus grand entier, puis deux
    // incréments du même poids la visent.
    let plus_grand = [0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00];
    let mut valeurs = plus_grand.to_vec();
    valeurs.extend(plus_grand);
    valeurs.extend(plus_grand);
    let colonnes: [(u64, Vec<u8>); 7] = [
        (21, vec![3, 1, b'n']),
        (66, vec![0x7d, 1, 5, 5]),
        (86, vec![0x7d, 0xa8, 0x01, 0xa4, 0x01, 0xa4, 0x01]),
        (87, valeurs),
        (112, vec![0x7d, 0, 1, 1]),
        (113, vec![2, 0]),
        (115, vec![0x7e, 1, 0]),
    ];
    let mut c = vec![0, 1, 0xab, 1, 1, 0, 0, 0, colonnes.len() as u8];
    for (spec, octets) in &colonnes {
        uleb(&mut c, *spec);
        uleb(&mut c, octets.len() as u64);
    }
    for (_, octets) in &colonnes {
        c.extend(octets);
    }
    let (valeur, _) = tauri::lire(&morceau(1, &c)).expect("le delta se lit");
    assert!(
        format!("{valeur:?}").contains(&i64::MAX.to_string()),
        "{valeur:?}"
    );
}

#[test]
fn des_morceaux_automerge_au_hasard_ne_font_jamais_paniquer() {
    let mut h = Hasard(graine(0x9E37_79B9_7F4A_7C15));
    let mut lus = 0;
    for tour in 0..tours(40_000) {
        let mut o = if tour % 2 == 0 {
            delta(&mut h)
        } else {
            document(&mut h)
        };
        if tour % 5 == 0 {
            o.extend(delta(&mut h));
        }
        if let Ok((valeur, _)) = tauri::lire(&o) {
            lus += 1;
            let _ = valeur;
        }
    }
    assert!(lus > 100, "seulement {lus} morceaux relus : tourne à vide");
}

#[test]
fn des_json_de_tauri_abimes_ne_font_jamais_paniquer() {
    let bon = r#"{"name":"p","boards":[{"id":"main","annotations":[{"type":"text","x":1.5e3,"text":"é😀 \n","on":true,"n":null}]}]}"#
        .as_bytes();
    assert!(tauri::lire(bon).is_ok(), "témoin : le JSON intact se lit");
    let mut h = Hasard(graine(0xD1B5_4A32_D192_ED03));
    for _ in 0..tours(40_000) {
        let _ = tauri::lire(&abimer(&mut h, bon.to_vec()));
    }
}

/// **Un canevas d'Obsidian abîmé** (fiche 503) : celui d'un inconnu. Lu, chacun de ses noms est unique
/// et chaque flèche tient à deux nœuds qui existent.
#[test]
fn des_canevas_abimes_ne_font_jamais_paniquer() {
    let lire = |t: &str| persist::json_canvas::lire(t, str::to_string);
    let bon = include_str!("../../../fuzz/graines/canevas/obsidian.canvas");
    assert!(lire(bon).is_ok(), "témoin : le canevas intact se lit");
    let mut h = Hasard(graine(0xC2B2_AE3D_27D4_EB4F));
    let mut lus = 0;
    for _ in 0..tours(40_000) {
        let o = abimer(&mut h, bon.as_bytes().to_vec());
        let Ok(c) = lire(&String::from_utf8_lossy(&o)) else {
            continue;
        };
        lus += 1;
        let notes = c.tableau.annotations.iter().map(|a| a.id());
        let fichiers = c.fichiers.iter().map(|f| f.carte.id());
        let mut noms = std::collections::HashSet::new();
        assert!(
            notes.chain(fichiers).all(|n| noms.insert(n)),
            "un nom double"
        );
        for a in &c.tableau.annotations {
            if let glucose_core::types::Annotation::Arrow {
                source_id: Some(s),
                target_id: Some(t),
                ..
            } = a
            {
                assert!(noms.contains(s.as_str()) && noms.contains(t.as_str()));
            }
        }
    }
    assert!(lus > 1_000, "seulement {lus} canevas relus : tourne à vide");
}

/// **Une photo abîmée** (🐞 323), de n'importe qui : l'alléger avant qu'elle parte ne tombe jamais, n'ajoute que quelques
/// octets, et une seconde fois n'y change plus rien.
#[test]
fn des_photos_abimees_s_allegent_sans_paniquer() {
    use glucose_core::discretion::alleger;
    let exif = b"II*\0\x08\0\0\0\x03\0\x0f\x01\x02\0\x06\0\0\0\x32\0\0\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\
        \x69\x87\x04\0\x01\0\0\0\x08\0\0\0\0\0\0\0Marque";
    let xmp = b"http://ns.adobe.com/xap/1.0/\0<dc:rights>x</dc:rights>";
    let presse = b"Photoshop 3.0\08BIM\x04\x04\0\0\0\0\0\x08\x1c\x02\x74\0\x03moi";
    let exif = [&b"Exif\0\0"[..], exif].concat();
    let mut jpeg = vec![0xFF, 0xD8];
    for (marque, corps) in [
        (0xE1, &exif[..]),
        (0xE1, xmp),
        (0xED, presse),
        (0xDA, b"points"),
    ] {
        jpeg.extend([0xFF, marque]);
        jpeg.extend((corps.len() as u16 + 2).to_be_bytes());
        jpeg.extend(corps);
    }
    jpeg.extend([1, 2, 0xFF, 0, 3, 0xFF, 0xD9]);
    let (mut png, mut webp) = (b"\x89PNG\r\n\x1a\n".to_vec(), Vec::new());
    for (nom, corps) in [
        (b"IHDR", &b"x"[..]),
        (b"eXIf", &exif[6..]),
        (b"IDAT", b"points"),
    ] {
        png.extend((corps.len() as u32).to_be_bytes());
        png.extend(nom);
        png.extend(corps);
        png.extend([0; 4]);
    }
    for (nom, corps) in [
        (b"VP8X", &[0x0C; 10][..]),
        (b"EXIF", &exif),
        (b"VP8 ", b"points"),
    ] {
        webp.extend(nom);
        webp.extend((corps.len() as u32).to_le_bytes());
        webp.extend(corps);
    }
    let webp = [b"RIFF\0\0\0\0WEBP", &webp[..]].concat();
    let iso = |nom: &[u8; 4], corps: &[u8]| {
        [&(corps.len() as u32 + 8).to_be_bytes()[..], nom, corps].concat()
    };
    let infe = iso(b"infe", b"\x02\0\0\0\0\x01\0\0Exif\0");
    let iloc = b"\0\0\0\0\x44\0\0\x01\0\x01\0\0\0\x01\0\0\0\x65\0\0\0\x3c";
    let meta = [
        vec![0; 4],
        iso(b"iinf", &[&[0, 0, 0, 0, 0, 1][..], &infe].concat()),
        iso(b"iloc", iloc),
    ];
    let heic = [
        iso(b"ftyp", b"heic\0\0\0\0"),
        iso(b"meta", &meta.concat()),
        iso(b"mdat", &[&[0; 4], &exif[6..]].concat()),
    ]
    .concat();
    assert_eq!(heic.len(), 0x65 + 0x3c, "sa table dit juste");
    let mut h = Hasard(graine(0x323));
    let mut lues = 0;
    for tour in 0..tours(30_000) {
        let photo = [&jpeg, &png, &webp, &heic][tour % 4].clone();
        let photo = abimer(&mut h, photo);
        let Some(legere) = alleger(&photo) else {
            continue;
        };
        // Trop abîmée pour qu'on sache ce qu'elle dit : vide, elle ne part pas.
        if legere.is_empty() {
            continue;
        }
        lues += 1;
        assert!(legere.len() <= photo.len() + 400, "tour {tour}");
        assert_eq!(alleger(&legere).as_ref(), Some(&legere), "tour {tour}");
    }
    assert!(lues > 1_000, "seulement {lues} photos lues : tourne à vide");
}

/// **Un dessin d'Excalidraw abîmé** (fiche 522) : celui d'un inconnu. Lu, ses noms sont uniques, chaque
/// flèche et chaque membrane tiennent à ce qui existe, et rien n'est posé hors du monde.
#[test]
fn des_dessins_abimes_ne_font_jamais_paniquer() {
    use glucose_core::persist::excalidraw::{self, Mesure, Mesures};
    let mesures = Mesures {
        note: Mesure {
            corps: 13.0,
            ligne: 16.9,
            marge: (10.0, 10.0),
        },
        texte: Mesure {
            corps: 14.0,
            ligne: 19.6,
            marge: (24.0, 16.0),
        },
    };
    let lire = |t: &str| excalidraw::lire(t, mesures, str::to_string);
    let bon = include_str!("../../../fuzz/graines/excalidraw/dessin.excalidraw");
    assert!(lire(bon).is_ok(), "témoin : le dessin intact se lit");
    let mut h = Hasard(graine(0x9FB2_1C65_1E98_DF25));
    let mut lus = 0;
    for _ in 0..tours(40_000) {
        let o = abimer(&mut h, bon.as_bytes().to_vec());
        let Ok(c) = lire(&String::from_utf8_lossy(&o)) else {
            continue;
        };
        lus += 1;
        let notes = &c.tableau.annotations;
        let mut noms = std::collections::HashSet::new();
        let images = c.dedans.iter().map(|d| d.image.id.as_str());
        assert!(
            (notes.iter().map(|a| a.id()).chain(images)).all(|n| noms.insert(n)),
            "un nom double"
        );
        let dans = c.dedans.iter().map(|d| d.image.membrane_id.as_deref());
        for m in notes.iter().map(|a| a.membrane_id()).chain(dans).flatten() {
            assert!(noms.contains(m), "une membrane qui n'est pas là");
        }
        for r in notes.iter().filter_map(|a| a.rect()) {
            let monde = glucose_core::monde::MONDE;
            let bords = [r.left, r.top, r.right(), r.bottom()];
            assert!(
                bords.iter().all(|n| n.abs() <= monde),
                "hors du monde : {r:?}"
            );
        }
        for a in notes {
            if let glucose_core::types::Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = a
            {
                let bouts = [source_id, target_id].into_iter().flatten();
                assert!(bouts.into_iter().all(|b| noms.contains(b.as_str())));
            }
        }
    }
    assert!(lus > 1_000, "seulement {lus} dessins relus : tourne à vide");
}

#[test]
fn des_documents_et_des_gestes_abimes_ne_font_jamais_paniquer() {
    let fichier = persist::decode(include_bytes!("persist_fixture/riche-v5.glucose"))
        .expect("témoin : le document intact se lit");
    let documents = persist::encode_document(&fichier.project);
    let geste = include_bytes!("persist_fixture/storyboard-v4.geste");
    assert!(persist::histoire::lire_geste(geste).is_ok(), "témoin");
    let mut h = Hasard(graine(0xA076_1D64_78BD_642F));
    for _ in 0..tours(20_000) {
        let _ = persist::decode_document(&abimer(&mut h, documents.clone()));
        let o = abimer(&mut h, geste.to_vec());
        let _ = persist::histoire::lire_geste(&o);
        let _ = persist::histoire::lire_instantane(&o);
    }
}

/// **Le fichier `.glucose` entier, abîmé** (C(3), 10/12) : le conteneur, sa table de sections et
/// l'histoire, pas seulement la charge utile — c'est ce qu'ouvre un fichier reçu d'un inconnu.
/// Le lecteur rend une erreur ou un document ; il ne panique jamais, et ne tourne pas sans fin.
#[test]
fn des_fichiers_glucose_entiers_abimes_ne_font_jamais_paniquer() {
    let fichier = include_bytes!("persist_fixture/riche-v5.glucose");
    assert!(
        persist::decode(fichier).is_ok(),
        "témoin : le fichier intact se lit"
    );
    let mut h = Hasard(graine(0x9E37_79B9_7F4A_7C15));
    for _ in 0..tours(4_000) {
        let o = abimer(&mut h, fichier.to_vec());
        let _ = persist::decode(&o);
        let _ = persist::asset_section_count(&o);
    }
}

/// **Un texte de couleur au hasard** : des chiffres, des `#`, des blancs, et des caractères de
/// plusieurs octets (é, €, un accent qui se combine, un émoji). Ce sont eux qui faisaient
/// découper le focus au milieu d'un caractère (🐞 171).
fn couleur(h: &mut Hasard) -> String {
    const PIECES: &[&str] = &[
        "#", "a", "F", "0", "9", "g", " ", "é", "€", "\u{301}", "🎨", "+", "-",
    ];
    (0..h.jusqu_a(11))
        .map(|_| PIECES[h.jusqu_a(PIECES.len())])
        .collect()
}

/// **Ce qu'un document porte, une fois lu, ne fait jamais paniquer ce qui s'en sert** (🐞 171,
/// l'ordre de 10 h 53). Les autres fuzz s'arrêtaient au décodage : un document qui se
/// lit n'était jamais **utilisé**. Ici, des couleurs au hasard vont sur une membrane, sur un texte
/// et dans un gabarit ; le document s'écrit, se relit comme un fichier ou une base de canevas
/// partagé, et chaque lecteur de couleur du noyau reçoit ce qu'il porte.
#[test]
fn les_couleurs_d_un_document_ne_font_jamais_paniquer_qui_les_lit() {
    use glucose_core::types::{Annotation, BoardZone, Preset, PresetSlot, Project};
    let mut h = Hasard(graine(0x00c0_1e75));
    for _ in 0..tours(3000) {
        let (c, fond) = (couleur(&mut h), couleur(&mut h));
        let mut projet = Project::new("couleurs");
        let tableau = &mut projet.boards[0];
        let mut membrane = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
        if let Annotation::Membrane { color, .. } = &mut membrane {
            *color = Some(c.clone());
        }
        let mut texte = Annotation::text("t", 10.0, 10.0, "x");
        if let Annotation::Text { color, .. } = &mut texte {
            *color = Some(fond.clone());
        }
        tableau.annotations.extend([membrane, texte]);
        projet.presets.push(Preset {
            id: "g".into(),
            name: "g".into(),
            description: String::new(),
            slots: vec![PresetSlot {
                id: "z".into(),
                name: "z".into(),
                color: c.clone(),
                description: String::new(),
                order: 0,
            }],
            is_builtin: false,
            created_at: 0,
        });
        let relu = persist::decode_document(&persist::encode_document(&projet))
            .expect("un document écrit se relit");
        let b = &relu.boards[0];
        for a in &b.annotations {
            let porte = a.couleur_propre().unwrap_or("");
            let _ = glucose_core::couleur::ecrite::lire(porte);
            let _ = glucose_core::membrane_focus::focus_background(Some(porte), Some(&fond), None);
        }
        let _ = glucose_core::membrane_focus::masque_du_focus(b, "m");
        let zone = BoardZone::new("g/z", 0.0, 0.0, 1.0, 1.0);
        let _ = glucose_core::gabarits::ce_que_montre(&zone, &relu);
    }
}
