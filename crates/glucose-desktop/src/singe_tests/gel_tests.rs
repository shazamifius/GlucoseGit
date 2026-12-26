//! **Un geste qui ne finit pas se dit.** Le singe tournait avec lui jusqu'à ce que la nuit l'arrête, sans un mot : cinq gels sont
//! passés pour des lenteurs. Un fil à part attend chaque geste ; le suivant ne vient pas, il nomme celui qui tourne, et la
//! partie échoue.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

/// Un geste prend des millisecondes. Une minute n'est pas un budget : au-delà, il ne finit pas.
const TERME: Duration = Duration::from_secs(60);

/// La graine de la partie en cours, pour la rejouer.
static GRAINE: AtomicU64 = AtomicU64::new(0);

pub(super) fn noter_la_graine(graine: u64) {
    GRAINE.store(graine, Ordering::Relaxed);
}

/// **Le fil qui attend chaque geste.** Lâchée, elle n'attend plus rien.
pub(super) struct Veille(Sender<String>);

impl Veille {
    /// Un gel ne se rattrape pas : le dire, puis finir le programme en échec.
    pub(super) fn new() -> Self {
        Self::avec(TERME, |geste| {
            let graine = GRAINE.load(Ordering::Relaxed);
            let mots =
                format!("le singe, graine {graine} : gel, ne finit pas en une minute : {geste}");
            super::noter_au_journal(&mots);
            eprintln!("{mots}");
            std::process::exit(101);
        })
    }

    fn avec(terme: Duration, au_gel: impl FnOnce(String) + Send + 'static) -> Self {
        let (dire, dit) = channel();
        std::thread::spawn(move || {
            let mut en_cours = String::from("avant le premier geste");
            loop {
                match dit.recv_timeout(terme) {
                    Ok(geste) => en_cours = geste,
                    Err(RecvTimeoutError::Disconnected) => return,
                    Err(RecvTimeoutError::Timeout) => return au_gel(en_cours),
                }
            }
        });
        Self(dire)
    }

    /// Ce qui se joue maintenant ; écrit aussi dans ce fichier, pour une partie tuée d'un coup (la mémoire).
    pub(super) fn au(&self, geste: String) {
        if let Some(fichier) = std::env::var_os("GLUCOSE_SINGE_GESTE") {
            let _ = std::fs::write(fichier, &geste);
        }
        let _ = self.0.send(geste);
    }
}

#[test]
fn singe_599_un_geste_sans_fin_se_nomme() {
    let (dire, dit) = channel();
    let veille = Veille::avec(Duration::from_secs(1), move |g| {
        let _ = dire.send(g);
    });
    veille.au("geste 1".into());
    veille.au("geste 2".into());
    let nomme = dit.recv_timeout(Duration::from_secs(20));
    assert_eq!(
        nomme.as_deref(),
        Ok("geste 2"),
        "le geste en cours, pas un autre"
    );
}

#[test]
fn singe_599_une_partie_finie_ne_gele_pas() {
    let (dire, dit) = channel::<String>();
    let veille = Veille::avec(Duration::from_secs(1), move |g| {
        let _ = dire.send(g);
    });
    veille.au("geste 1".into());
    drop(veille);
    assert!(dit.recv_timeout(Duration::from_secs(2)).is_err());
}
