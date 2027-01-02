//! **Dire au téléphone ce que les images coûtent** (60) : depuis Android 13, `APerformanceHint` prend le travail de chaque image et le temps
//! qu'elle avait, et le système règle la vitesse du processeur pour qu'elle y tienne. Avant, ou si le fabricant ne l'a pas branché, il
//! rend une adresse nulle : Glucose le note une fois dans son journal, et ne dit plus rien.

use super::battement::fonction;
use std::ffi::c_void;
use std::time::Duration;

type Session = *mut c_void;
type Dire = unsafe extern "C" fn(Session, i64) -> i32;

/// Ce que le système a ouvert pour le fil qui dessine.
struct Ouverte {
    session: Session,
    viser: Dire,
    rapporter: Dire,
    vise: Duration,
}

enum Etat {
    PasEncore,
    Sourd,
    Ouverte(Ouverte),
}

/// À appeler sur le fil de Glucose. La session ne s'ouvre qu'à la première image en mouvement : elle a besoin de la période de l'écran.
pub fn brancher() {
    let mut etat = Etat::PasEncore;
    glucose_desktop::plateforme::effort::installer(Box::new(move |travail, periode| {
        if matches!(etat, Etat::PasEncore) {
            etat = ouvrir(periode).map_or(Etat::Sourd, Etat::Ouverte);
            let ecoute = matches!(etat, Etat::Ouverte(_));
            glucose_desktop::dire!(
                "[Glucose] effort : le téléphone {} ce que les images coûtent ({} µs visées)",
                if ecoute { "écoute" } else { "n'écoute pas" },
                periode.as_micros()
            );
        }
        if let Etat::Ouverte(ouverte) = &mut etat {
            ouverte.dire(travail, periode);
        }
    }));
}

impl Ouverte {
    fn dire(&mut self, travail: Duration, periode: Duration) {
        // SAFETY: la session vit autant que le processus, et ce fil est le seul à s'en servir ; les deux durées sont plus grandes que zéro.
        unsafe {
            if periode != self.vise && (self.viser)(self.session, nanos(periode)) == 0 {
                self.vise = periode;
            }
            (self.rapporter)(self.session, nanos(travail));
        }
    }
}

fn nanos(d: Duration) -> i64 {
    i64::try_from(d.as_nanos()).unwrap_or(i64::MAX).max(1)
}

fn ouvrir(periode: Duration) -> Option<Ouverte> {
    let [gerant, creer, viser, rapporter] = [
        c"APerformanceHint_getManager",
        c"APerformanceHint_createSession",
        c"APerformanceHint_updateTargetWorkDuration",
        c"APerformanceHint_reportActualWorkDuration",
    ]
    .map(fonction);
    if [gerant, creer, viser, rapporter]
        .iter()
        .any(|f| f.is_null())
    {
        return None;
    }
    // SAFETY: les quatre adresses viennent du système, sous ces noms ; ce sont leurs signatures dans `android/performance_hint.h`.
    let (gerant, creer, viser, rapporter) = unsafe {
        (
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> *mut c_void>(gerant),
            std::mem::transmute::<
                *mut c_void,
                unsafe extern "C" fn(*mut c_void, *const i32, usize, i64) -> Session,
            >(creer),
            std::mem::transmute::<*mut c_void, Dire>(viser),
            std::mem::transmute::<*mut c_void, Dire>(rapporter),
        )
    };
    // SAFETY: un gérant nul s'arrête là ; le fil nommé est celui-ci, de ce processus ; le système copie la liste avant de rendre la main.
    let session = unsafe {
        let gerant = gerant();
        if gerant.is_null() {
            return None;
        }
        let fil = libc::gettid();
        creer(gerant, &raw const fil, 1, nanos(periode))
    };
    (!session.is_null()).then_some(Ouverte {
        session,
        viser,
        rapporter,
        vise: periode,
    })
}
