//! **Une version que nul autre Store n'a portée** (fiche 399 § 4) : le passé de la Time Machine est
//! un second Store dessiné à la place du présent ; les caches du dessin se règlent sur la version.

use super::Store;

#[test]
fn passe_31_deux_stores_ne_partagent_jamais_une_version() {
    let (mut present, mut passe) = (Store::new("présent"), Store::new("passé"));
    present.bump_version();
    passe.bump_version();
    assert_ne!(present.version, passe.version);
    let avant = present.version;
    present.bump_version();
    assert!(present.version > avant, "elle ne fait que monter");
    assert_ne!(present.version, passe.version);
}
