//! **Le fuzz de la synchronisation** (le singe, étape 3) : ce que la salle reçoit vient d'un autre
//! appareil, donc d'un inconnu possible. Des lettres valides sont abîmées au hasard (octets changés,
//! coupés, ajoutés, longueurs gonflées) et lues : aucune ne doit paniquer ni réserver une
//! mémoire démesurée. Sans dépendance et déterministe (xorshift à graine fixe) : il tourne avec la
//! suite, et un échec se rejoue à l'identique.

use glucose_core::salle::code::Code;
use glucose_core::salle::lettre::{Corps, Lettre};
use glucose_core::store::journal::Main;
use glucose_core::types::Project;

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

fn lettre(corps: Corps) -> Lettre {
    Lettre {
        marque: "abc-1".into(),
        appareil: String::new(),
        nom: "Moi".into(),
        couleur: 3,
        main: Main::Humain,
        corps,
    }
}

fn lettres_valides() -> Vec<Vec<u8>> {
    [
        Corps::Base(Box::new(Project::new("essai"))),
        Corps::Curseur {
            tableau: "main".into(),
            x: 12.5,
            y: -3.0,
        },
        Corps::Objet {
            cle: "photo".into(),
            octets: vec![7; 300],
        },
        Corps::Demande {
            cles: vec!["a".into(), "b".into()],
            bonjour: true,
        },
        Corps::VideoDemande {
            cle: "v".into(),
            depuis: 42,
        },
        Corps::VideoMorceau {
            cle: "v".into(),
            debut: 0,
            total: 10,
            octets: vec![1, 2, 3],
            empreinte: Some([9; 32]),
        },
        Corps::Selection {
            tableau: "main".into(),
            ids: vec!["x".into(), "y".into()],
            en_tout: 2,
            age: 5,
        },
    ]
    .into_iter()
    .map(|c| lettre(c).ecrire())
    .collect()
}

fn abimer(h: &mut Hasard, mut o: Vec<u8>) -> Vec<u8> {
    for _ in 0..1 + h.jusqu_a(4) {
        match h.jusqu_a(6) {
            0 if !o.is_empty() => {
                let i = h.jusqu_a(o.len());
                o[i] = h.suivant() as u8;
            }
            1 if !o.is_empty() => {
                let i = h.jusqu_a(o.len());
                o[i] ^= 1 << h.jusqu_a(8);
            }
            2 => o.truncate(h.jusqu_a(o.len() + 1)),
            3 => {
                let i = h.jusqu_a(o.len() + 1);
                o.insert(i, h.suivant() as u8);
            }
            // Une longueur gonflée : le piège d'un lecteur qui réserve avant de vérifier.
            4 if !o.is_empty() => {
                let i = h.jusqu_a(o.len());
                o[i] = 0xff;
                if i + 1 < o.len() {
                    o[i + 1] = 0xff;
                }
            }
            _ => {
                let i = h.jusqu_a(o.len() + 1);
                o.splice(i..i, (0..h.jusqu_a(40)).map(|_| h.suivant() as u8));
            }
        }
    }
    o
}

#[test]
fn des_lettres_abimees_ne_font_jamais_paniquer_le_lecteur() {
    let mut h = Hasard(graine(0x9E37_79B9_7F4A_7C15));
    let valides = lettres_valides();
    for v in &valides {
        assert!(Lettre::lire(v).is_ok(), "témoin : la lettre intacte se lit");
    }
    let mut lues = 0;
    for tour in 0..tours(60_000) {
        let base = valides[tour % valides.len()].clone();
        let o = abimer(&mut h, base);
        let _ = Lettre::schema_de(&o);
        if Lettre::lire(&o).is_ok() {
            lues += 1;
        }
    }
    // Des octets tout à fait au hasard, aussi.
    for _ in 0..tours(20_000) {
        let n = h.jusqu_a(200);
        let o: Vec<u8> = (0..n).map(|_| h.suivant() as u8).collect();
        let _ = Lettre::lire(&o);
    }
    assert!(
        lues > 0,
        "le fuzz abîme trop : aucune lettre ne se relit plus"
    );
}

#[test]
fn des_codes_colles_abimes_ne_font_jamais_paniquer() {
    let mut h = Hasard(graine(0xD1B5_4A32_D192_ED03));
    let bon = Code::neuf_administre([5; 32])
        .texte_admin()
        .expect("le code");
    for _ in 0..tours(30_000) {
        let o = abimer(&mut h, bon.clone().into_bytes());
        let _ = Code::lire_le_texte(&String::from_utf8_lossy(&o));
    }
    assert!(
        Code::lire_le_texte(&bon).is_some(),
        "témoin : le code intact se lit"
    );
}
