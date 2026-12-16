//! **La garde de la porte, sous Android** (🐞 141, option A, fiche 376) : tant que la porte aux
//! IA publiques est ouverte, `MainActivity.ouvrirLaGarde` lance le service au premier plan
//! `PorteOuverte` — Glucose n'est plus gelé quand on passe à l'appli Claude —, et
//! `fermerLaGarde` l'arrête. Le bouton « Fermer la porte » de sa notification revient par
//! [`Java_com_glucose_app_MainActivity_recevoirLaPorteFermee`].

use winit::platform::android::activity::AndroidApp;

/// Branche la garde de cette activité : la dernière née remplace la précédente.
pub fn brancher(app: &AndroidApp) {
    let activite = crate::java::Activite::de(app);
    glucose_desktop::plateforme::garde::installer(Box::new(move |ouverte| {
        if ouverte {
            activite.appeler(jni::jni_str!("ouvrirLaGarde"), "garde de la porte");
        } else {
            activite.appeler(jni::jni_str!("fermerLaGarde"), "garde de la porte");
        }
    }));
}

/// **« Fermer la porte », touché dans la notification** : la porte se ferme sur ce fil ; la
/// boucle, en pause, la rangera à son retour.
#[no_mangle]
pub extern "system" fn Java_com_glucose_app_MainActivity_recevoirLaPorteFermee(
    _env: jni::EnvUnowned<'_>,
    _classe: jni::objects::JClass<'_>,
) {
    glucose_desktop::plateforme::garde::demander_la_fermeture();
}
