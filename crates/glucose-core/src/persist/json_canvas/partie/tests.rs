use super::*;

const NOTE: &str = "intro

# Un: titre | ici
du texte

## Dedans
```
# pas un titre
```
la suite
## Dedans, encore
fin

# Autre
## Dedans
ailleurs
un paragraphe
sur deux lignes ^para

- un point ^point
  - dessous
- l'autre

avant
2023 fut sec ^an

# !!!
signes

| a | b |
|---|---|

^table";

/// **Un titre prend sa section**, sous-titres compris, ponctuation mise à part ; un chemin de titres descend
/// dans le bon ; un titre de code n'en est pas un.
#[test]
fn partie_507_un_titre_prend_sa_section() {
    let p = |sous: &str| partie(NOTE, sous);
    let un = p("#un titre ici").expect("trouvée");
    assert!(
        un.starts_with("# Un: titre | ici\n") && un.ends_with("\nfin"),
        "{un}"
    );
    let dedans = "## Dedans\n```\n# pas un titre\n```\nla suite";
    assert_eq!(p("#Dedans").as_deref(), Some(dedans));
    let autre = p("#Autre#Dedans").expect("trouvée");
    assert!(autre.starts_with("## Dedans\nailleurs"), "{autre}");
    let signes = p("#!!!").expect("trouvée");
    assert!(signes.starts_with("# !!!\nsignes"), "{signes}");
    for absent in [
        "#pas un titre",
        "#Parti",
        "#Autre#Parti",
        "#Autre#???",
        "#",
        "",
    ] {
        assert_eq!(p(absent), None, "{absent}");
    }
}

/// **Un bloc marqué** : son paragraphe, son point de liste et ses sous-points, ou ce que la marque suit ; la
/// marque s'en va. Une ligne qui commence par une année n'est pas un point de liste.
#[test]
fn partie_507_un_bloc_marque() {
    let p = |sous: &str| partie(NOTE, sous);
    let para = "ailleurs\nun paragraphe\nsur deux lignes";
    assert_eq!(p("#^para").as_deref(), Some(para));
    assert_eq!(p("#^point").as_deref(), Some("- un point\n  - dessous"));
    assert_eq!(p("#^an").as_deref(), Some("avant\n2023 fut sec"));
    assert_eq!(p("#^table").as_deref(), Some("| a | b |\n|---|---|"));
    assert_eq!(p("#^parti"), None);
    assert_eq!(p("#^able"), None, "une fin de nom n'est pas le nom");
    assert_eq!(partie("^seul", "#^seul"), None);
}
