//! Un clavier dont le fil ne tourne que quand l'épreuve le dit.

use crate::plateforme::clavier::{Clavier, Envoi, EtatDuClavier, Genre, Lu};
use std::ops::Range;
use std::sync::{Arc, Mutex, MutexGuard};

/// Un envoi qui attend : ce qu'il pose, son numéro, le rang d'où il part.
type Attendu = (EtatDuClavier, u64, Option<u64>);

#[derive(Default)]
struct Interieur {
    tient: EtatDuClavier,
    rang: u64,
    sur: u64,
    file: Vec<Attendu>,
    sorti: bool,
    genre: Option<Genre>,
    /// Le mot que le clavier compose de son côté, et ce qu'il en a dit sans que ce soit écrit.
    mot: String,
    en_route: Vec<String>,
}

#[derive(Clone, Default)]
pub(super) struct Faux(Arc<Mutex<Interieur>>);

impl Clavier for Faux {
    fn montrer(&self, genre: Genre) {
        let mut c = self.dedans();
        c.sorti = true;
        c.genre = Some(genre);
    }
    fn ecrire(&self, e: Envoi<'_>) {
        (self.dedans().file).push((e.etat.clone(), e.numero, e.rang));
    }
    fn cacher(&self) {
        self.dedans().sorti = false;
    }
    fn lire(&self) -> Lu {
        let c = self.dedans();
        Lu {
            etat: c.tient.clone(),
            rang: c.rang,
            sur: c.sur,
        }
    }
}

impl Faux {
    fn dedans(&self) -> MutexGuard<'_, Interieur> {
        self.0.lock().unwrap()
    }

    /// Le fil de l'interface d'Android passe : il prend ce qui attendait, dans l'ordre — sauf ce
    /// qui part d'un rang dépassé.
    pub fn servir(&self) {
        let file = std::mem::take(&mut self.dedans().file);
        for (etat, numero, rang) in file {
            let mut c = self.dedans();
            if rang.is_some_and(|r| r != c.rang) {
                continue;
            }
            // Le mot se laisse : `restartInput`, et ce qui était en route ne vient plus.
            if etat.composition.is_none() && (rang.is_none() || c.tient.composition.is_some()) {
                c.mot.clear();
                c.en_route.clear();
            }
            c.tenir(etat);
            c.sur = numero;
        }
    }

    /// L'utilisateur tape, ou une suggestion réécrit : le clavier tient un autre état.
    pub fn taper(&self, texte: &str, curseur: usize) {
        self.tenir(EtatDuClavier {
            texte: texte.into(),
            selection: (curseur, curseur),
            composition: None,
        });
    }
    pub fn tenir(&self, etat: EtatDuClavier) {
        self.dedans().tenir(etat);
    }

    /// Une touche qui écrit aussitôt : la lettre entre à la place du curseur.
    pub fn frapper(&self, lettre: char) {
        let tient = self.tient();
        let (a, b) = tient.selection;
        let texte = remplacer(&tient.texte, a.min(b)..a.max(b), &lettre.to_string());
        self.taper(&texte, a.min(b) + lettre.len_utf16());
    }

    /// **Une touche d'un clavier qui compose** : il ne dit pas la lettre, il redit son mot entier —
    /// et ce mot est encore en route.
    pub fn composer(&self, lettre: char) {
        let mut c = self.dedans();
        c.mot.push(lettre);
        let mot = c.mot.clone();
        c.en_route.push(mot);
    }
    /// Le premier mot en route s'écrit : à la place de celui qui se composait, ou de la sélection.
    pub fn arriver(&self) {
        let mut c = self.dedans();
        if c.en_route.is_empty() {
            return;
        }
        let mot = c.en_route.remove(0);
        let (a, b) = c.tient.composition.unwrap_or(c.tient.selection);
        let (a, b) = (a.min(b), a.max(b));
        let fin = a + mot.encode_utf16().count();
        let etat = EtatDuClavier {
            texte: remplacer(&c.tient.texte, a..b, &mot),
            selection: (fin, fin),
            composition: Some((a, fin)),
        };
        c.tenir(etat);
    }
    /// Android dit au clavier où est le curseur : s'il a quitté son mot, le clavier le laisse.
    pub fn prevenir(&self) {
        let mut c = self.dedans();
        let fin = c.tient.composition.map(|(_, fin)| (fin, fin));
        if c.en_route.is_empty() && fin != Some(c.tient.selection) {
            c.mot.clear();
            let etat = EtatDuClavier {
                composition: None,
                ..c.tient.clone()
            };
            c.tenir(etat);
        }
    }

    pub fn tient(&self) -> EtatDuClavier {
        self.dedans().tient.clone()
    }
    pub fn genre(&self) -> Option<Genre> {
        self.dedans().genre
    }
    pub fn oublier_le_genre(&self) {
        self.dedans().genre = None;
    }
    pub fn sorti(&self) -> bool {
        self.dedans().sorti
    }
    /// Le geste retour l'a rentré, et Android ne le dit pas.
    pub fn rentrer(&self) {
        self.dedans().sorti = false;
    }
}

impl Interieur {
    fn tenir(&mut self, etat: EtatDuClavier) {
        self.tient = au_tampon(etat);
        self.rang += 1;
    }
}

/// Ce texte, ces unités remplacées.
fn remplacer(texte: &str, plage: Range<usize>, par: &str) -> String {
    let mut unites: Vec<u16> = texte.encode_utf16().collect();
    unites.splice(plage, par.encode_utf16());
    String::from_utf16(&unites).unwrap()
}

/// Le tampon de `GameTextInput` : 65 536 octets de l'UTF-8 de Java, zéro final compris. Ce qui n'y
/// tient pas se relit vide (vu au téléphone virtuel).
fn au_tampon(etat: EtatDuClavier) -> EtatDuClavier {
    let java: usize = (etat.texte.chars())
        .map(|c| match c {
            '\0' => 2,
            c if c.len_utf8() == 4 => 6,
            c => c.len_utf8(),
        })
        .sum();
    if java < 65_536 {
        etat
    } else {
        EtatDuClavier::default()
    }
}
