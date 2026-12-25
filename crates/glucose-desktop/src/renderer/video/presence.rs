//! **Les épreuves qui ont besoin d'un lecteur de vidéos le demandent ici**, sur tous les systèmes : Android compris, où celles de
//! [`super::epreuves`] ne sont pas.

/// **Le lecteur du système est-il là ?** Sous `nix develop` (où les greffons de GStreamer sont
/// portés) et sous Wine (`outils/essai_wine.sh` pose `GLUCOSE_EXIGER_LES_VIDEOS`), il doit
/// l'être : son absence est une faute. Ailleurs (une machine sans GStreamer, un Windows sans
/// décodeur H.264), l'épreuve n'a rien à éprouver.
pub(crate) fn present() -> bool {
    let la = super::lisible_ici();
    #[cfg(target_os = "linux")]
    let exige = super::gst::GREFFONS.is_some();
    #[cfg(not(target_os = "linux"))]
    let exige = false;
    let exige = exige || std::env::var_os("GLUCOSE_EXIGER_LES_VIDEOS").is_some();
    if !la {
        crate::sautee::sautee("un lecteur de vidéos", exige);
    }
    la
}
