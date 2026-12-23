//! **Le geste retour** (🐞 249) : Glucose dit d'avance s'il le prend, et `MainActivity` le lui rend.

use jni::objects::JClass;
use jni::EnvUnowned;
use winit::platform::android::activity::AndroidApp;

pub fn brancher(app: &AndroidApp) {
    let activite = super::java::Activite::de(app);
    glucose_desktop::plateforme::retour::installer(Box::new(move |oui| {
        let methode = match oui {
            true => jni::jni_str!("prendreLeRetour"),
            false => jni::jni_str!("laisserLeRetour"),
        };
        activite.appeler(methode, "geste retour");
    }));
}

#[no_mangle]
pub extern "system" fn Java_com_glucose_app_MainActivity_recevoirLeRetour<'l>(
    _env: EnvUnowned<'l>,
    _classe: JClass<'l>,
) {
    glucose_desktop::plateforme::retour::recevoir();
}
