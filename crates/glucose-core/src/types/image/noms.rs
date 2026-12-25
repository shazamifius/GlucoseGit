//! **Le nom des photos** (fiche 329) : « plan-facade-v3.jpg » reste sur cet appareil.
//!
//! La clé d'une photo est dans chaque geste, donc chez tous ceux qui partagent le canevas, pour toujours. Elle finissait par
//! le nom du fichier ; elle finit maintenant par « image.jpg », et le nom vit ici, à côté du document. **Tout ce qui montre,
//! trie ou écrit le nom d'une photo le demande ici**, nulle part ailleurs : une photo posée avant porte encore le sien
//! dans sa clé.

use super::BoardImage;
use std::collections::BTreeMap;

/// Pour chaque clé, le nom du fichier d'où vient la photo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NomsDesPhotos(BTreeMap<String, String>);

impl NomsDesPhotos {
    /// Cette clé s'appelle ainsi. Un nom vide ne dit rien.
    pub fn retenir(&mut self, cle: &str, nom: &str) {
        if !nom.is_empty() {
            self.0.insert(cle.to_string(), nom.to_string());
        }
    }

    /// Le nom retenu ici pour cette clé, sans regarder ce qu'elle dit elle-même.
    pub fn retenu(&self, cle: &str) -> Option<&str> {
        self.0.get(cle).map(String::as_str)
    }

    /// Le nom de cette clé : celui qu'on a retenu, sinon le dernier morceau de son chemin.
    pub fn de_la_cle<'a>(&'a self, cle: &'a str) -> Option<&'a str> {
        self.retenu(cle).or_else(|| {
            let (_, nom) = cle.rsplit_once(['/', '\\'])?;
            Some(nom).filter(|n| !n.is_empty())
        })
    }

    /// **Le nom de cette photo** (fiche 225) : celui du fichier d'où elle vient. Une image collée (`collee:…`), détourée
    /// (`detouree:…`) n'en a pas.
    pub fn de<'a>(&'a self, img: &'a BoardImage) -> Option<&'a str> {
        self.de_la_cle(img.src.as_deref()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Le nom retenu passe devant la clé** ; sans lui, une photo d'avant garde le sien, et une neuve dit « image.jpg ».
    #[test]
    fn nom_329_le_nom_retenu_passe_devant_la_cle() {
        let mut noms = NomsDesPhotos::default();
        noms.retenir("fichier:d/e/image.jpg", "plan-facade-v3.jpg");
        noms.retenir("fichier:d/f/image.jpg", "");
        let dit = |cle| noms.de_la_cle(cle);
        assert_eq!(dit("fichier:d/e/image.jpg"), Some("plan-facade-v3.jpg"));
        assert_eq!(dit("fichier:d/f/image.jpg"), Some("image.jpg"));
        assert_eq!(dit("fichier:d/e/avant.jpg"), Some("avant.jpg"));
        assert_eq!(dit("D:\\chat.png"), Some("chat.png"));
        assert_eq!((dit("collee:42"), dit("/x/")), (None, None));
    }
}
