//! **La cadence de l'écran du téléphone** (🐞 573) : le système la dit à la première image, puis à chaque fois qu'elle change — un écran
//! passe de 60 à 120 Hz sous le doigt, et revient. `winit` ne la connaît pas sous Android.
//!
//! Depuis Android 11, `AChoreographer` rappelle Glucose sur son propre fil, quand sa boucle s'éveille. Avant, l'écran se lit une fois,
//! au lancement, par Java.

use glucose_desktop::plateforme::battement::dire;
use std::ffi::{c_void, CStr};
use winit::platform::android::activity::AndroidApp;

/// Un métronome du système ; on ne voit que son adresse.
type Metronome = *mut c_void;
type Rappel = unsafe extern "C" fn(periode_ns: i64, donnees: *mut c_void);

/// À appeler sur le fil de Glucose : c'est sa boucle qui rendra les rappels.
pub fn brancher(app: &AndroidApp) {
    if !suivre() {
        lire_une_fois(app);
    }
}

unsafe extern "C" fn change(periode_ns: i64, _: *mut c_void) {
    dire(periode_ns);
}

/// Demande au système de dire la période, maintenant et à chaque changement ; faux s'il ne sait pas le faire.
fn suivre() -> bool {
    let (metronome, inscrire) = (
        fonction(c"AChoreographer_getInstance"),
        fonction(c"AChoreographer_registerRefreshRateCallback"),
    );
    if metronome.is_null() || inscrire.is_null() {
        return false;
    }
    // SAFETY: les deux adresses viennent du système, sous ces noms ; ce sont leurs signatures dans `android/choreographer.h`.
    let (metronome, inscrire) = unsafe {
        (
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn() -> Metronome>(metronome),
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(Metronome, Rappel, *mut c_void)>(
                inscrire,
            ),
        )
    };
    // SAFETY: rend une adresse nulle si ce fil n'a pas de boucle ; sinon le métronome vit autant que ce fil. Le rappel ne lit pas ses données.
    unsafe {
        let ici = metronome();
        if !ici.is_null() {
            inscrire(ici, change, std::ptr::null_mut());
        }
        !ici.is_null()
    }
}

/// L'adresse de cette fonction du système, ou rien : celles-ci manquent aux Android d'avant.
pub(super) fn fonction(nom: &CStr) -> *mut c_void {
    // SAFETY: un nom fini par zéro, cherché dans les bibliothèques déjà chargées.
    unsafe { libc::dlsym(libc::RTLD_DEFAULT, nom.as_ptr()) }
}

fn lire_une_fois(app: &AndroidApp) {
    super::java::Activite::de(app).sur_elle("cadence de l'écran", |env, activite| {
        let fenetres = env
            .call_method(
                activite,
                jni::jni_str!("getWindowManager"),
                jni::jni_sig!("()Landroid/view/WindowManager;"),
                &[],
            )?
            .l()?;
        let ecran = env
            .call_method(
                &fenetres,
                jni::jni_str!("getDefaultDisplay"),
                jni::jni_sig!("()Landroid/view/Display;"),
                &[],
            )?
            .l()?;
        let hertz = env
            .call_method(
                &ecran,
                jni::jni_str!("getRefreshRate"),
                jni::jni_sig!("()F"),
                &[],
            )?
            .f()?;
        if hertz > 0.0 {
            dire((1e9 / f64::from(hertz)) as i64);
        }
        Ok(())
    });
}
