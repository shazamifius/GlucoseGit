//! En combien de bandes découper une passe qui couvre l'écran — et pourquoi ce nombre se
//! **constate** au lieu de se choisir.
//!
//! # Pourquoi ce module existe
//!
//! Trois passes se découpent en bandes horizontales : la composition des tuiles, les lueurs et
//! le papier des nœuds vus de loin. Elles ne partagent pas leur peinture — l'une écrit des
//! pixels prémultipliés par quatre octets, une autre passe par `PixmapMut` — mais elles posent
//! exactement la même question, et une réponse écrite deux fois finit toujours par diverger.
//! Les deux dernières partagent aussi la découpe ([`par_bandes`]).

/// Deux bornes, et la seconde est la seule qui dise quelque chose.
///
/// * **Ce que la machine annonce** : au-delà, les bandes se disputeraient les mêmes cœurs.
/// * **Le nombre de LIGNES que le travail touche** : une bande doit contenir au moins une
///   ligne à peindre, sinon le fil se lance pour rien — une vingtaine de microsecondes.
///
/// # Pourquoi ce n'est pas le nombre d'OBJETS, et c'est une erreur que j'ai faite
///
/// La première version bornait par le nombre d'objets à poser, en se disant qu'une bande sans
/// objet ne fait rien. C'est vrai, et hors sujet : **un seul objet peut couvrir tout l'écran**.
///
/// La chronique l'a montré sans appel. Après avoir découpé les lueurs, `glisser un noeud`
/// tombait de 18,08 à 2,44 ms — sept fois moins — mais `editer du texte` restait à 9,74. La
/// différence entre les deux gestes : on édite **une** carte à la fois. Un objet, donc un fil,
/// donc aucun partage, pour une lueur qui couvrait la moitié de l'écran.
///
/// Le travail ne se compte pas en objets. Il se compte en lignes.
///
/// Le nombre de fils de la machine ne change pas d'une image à l'autre : on le lit une fois.
/// Ce qui change — un jeu qui occupe les cœurs — se verra dans le **débit**, et c'est un autre
/// mécanisme que celui-ci.
pub(super) fn bandes_utiles(lignes_de_travail: u32) -> usize {
    static FILS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let fils = *FILS.get_or_init(|| {
        std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get)
    });
    fils.min(lignes_de_travail as usize).max(1)
}

/// **Combien de bandes pour un fil** : une passe se découpe en plus de bandes que de fils, prises à
/// mesure par le premier fil libre (le chef, 08/12 09 h 13). Une bande par fil faisait attendre
/// l'image sur la plus chargée — les nœuds n'occupent souvent qu'une part de l'écran (fiche 283)
/// — ou sur le fil que l'ordonnanceur a mis de côté.
const BANDES_PAR_FIL: usize = 4;

/// **La découpe d'une passe** qui touche `lignes` lignes : (bandes, fils).
pub(super) fn decoupe(lignes: u32) -> (usize, usize) {
    let fils = bandes_utiles(lignes);
    let bandes = if fils <= 1 { 1 } else { fils * BANDES_PAR_FIL };
    (bandes.min(lignes.max(1) as usize), fils)
}

/// **Peint les lignes `[haut, bas)` en `bandes` bandes égales, prises à mesure par au plus `fils`
/// fils** — le fil appelant en est un, plutôt que d'attendre les autres.
///
/// `pixels` est l'image entière, `par_ligne` éléments par ligne ; `peindre` reçoit chaque bande et
/// le rang de sa première ligne dans l'image. Les bandes sont disjointes : rien ne se partage,
/// rien ne se synchronise que la file des bandes, un verrou par bande.
pub(super) fn par_bandes<T: Send>(
    pixels: &mut [T],
    par_ligne: usize,
    (haut, bas): (usize, usize),
    (bandes, fils): (usize, usize),
    peindre: impl Fn(&mut [T], usize) + Sync,
) {
    let lignes = pixels.len() / par_ligne.max(1);
    let (haut, bas) = (haut.min(lignes), bas.min(lignes));
    if bas <= haut || par_ligne == 0 {
        return;
    }
    let par_bande = (bas - haut).div_ceil(bandes.max(1));
    let zone = &mut pixels[haut * par_ligne..bas * par_ligne];
    let taches = zone.chunks_mut(par_bande * par_ligne).enumerate();
    let taches = taches.map(|(rang, bande)| (bande, haut + rang * par_bande));
    if fils <= 1 || bandes <= 1 {
        taches.for_each(|(bande, premiere)| peindre(bande, premiere));
        return;
    }
    let file = std::sync::Mutex::new(taches);
    let travailler = || loop {
        let tache = file
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .next();
        let Some((bande, premiere)) = tache else {
            return;
        };
        peindre(bande, premiere);
    };
    std::thread::scope(|portee| {
        for _ in 1..fils.min(bandes) {
            portee.spawn(travailler);
        }
        travailler();
    });
}

#[cfg(test)]
mod tests {
    use super::bandes_utiles;

    #[test]
    fn test_le_nombre_de_bandes_se_compte_en_lignes_et_pas_en_objets() {
        assert_eq!(bandes_utiles(0), 1, "rien a peindre : aucun fil a lancer");
        assert_eq!(bandes_utiles(1), 1, "une seule ligne ne se partage pas");
        assert_eq!(bandes_utiles(3), 3, "jamais plus de bandes que de lignes");
        // Le cas qui a coute une session : UN objet qui couvre l'ecran merite tous les fils.
        assert!(
            bandes_utiles(800) > 1,
            "huit cents lignes de travail doivent se partager, fussent-elles d'un seul objet"
        );
    }
}
