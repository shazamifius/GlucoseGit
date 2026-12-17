# Contribuer à Glucose

Merci de l'intérêt que vous portez à Glucose. Les contributions sont bienvenues sous toutes
leurs formes, et **les retours d'usage comptent autant que le code** : dire qu'un geste est
pénible, qu'une chose manque ou qu'une autre est belle aide à décider de la suite.

## Quelle version ?

Ce dépôt porte **Glucose Rust**, sur la branche `main`. L'ancienne version, **Glucose Tauri**
(branche `tauri-v1.0.1`), est figée : elle ne reçoit plus de correctifs, et une contribution
qui la vise ne sera pas intégrée. Un défaut constaté dans Glucose Tauri reste intéressant s'il
existe aussi dans Glucose Rust.

## Donner un avis, signaler un problème

- **Une idée, une question, un avis** : les
  [Discussions](https://github.com/shazamifius/GlucoseGit/discussions). C'est l'endroit pour en
  parler avant d'écrire du code.
- **Un bug** : une [issue](https://github.com/shazamifius/GlucoseGit/issues/new/choose). Dites
  ce que vous faisiez, ce que vous attendiez, ce qui s'est passé, et sur quelle machine
  (système, carte graphique, taille d'écran).
- **Une faille de sécurité** : jamais en public. Suivez [`SECURITY.md`](SECURITY.md).

## Compiler et lancer

Il faut [Rust](https://rustup.rs) (version stable), et rien d'autre : ni Node.js, ni outil
tiers. Sous Linux, les dialogues de fichiers demandent GTK 3 (`libgtk-3-dev`).

```bash
cargo run -p glucose-desktop --release
```

## Avant de proposer du code

Ces trois commandes doivent passer, sans exception :

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Et ces règles tiennent tout le projet (la méthode et les standards de code qui les détaillent
vivent dans la documentation d'ingénierie, privée).

- **Le noyau n'a aucune dépendance.** `crates/glucose-core` garde un `[dependencies]` vide :
  modèle, géométrie, hachage, format de fichier, tout est écrit sur la bibliothèque standard.
  Ailleurs, une dépendance se défend par une impossibilité de faire sans, pas par le confort.
- **Rien à moitié.** Une fonctionnalité n'est finie que si elle est branchée, visible,
  annulable et enregistrée. Un bouton dont la fonction n'existe pas le dit ; il ne fait
  jamais semblant.
- **Glucose Tauri dit *quoi*, jamais *comment*.** Il est la référence de ce que Glucose doit
  faire et montrer. Son code n'est pas un modèle : on ne traduit pas le TypeScript, on
  recrée.
- **La fluidité ne se négocie pas.** Un travail lourd se découpe pour tenir dans le temps libre
  de chaque image : le rendu n'attend jamais. Une optimisation arrive avec sa mesure, avant et
  après.
- **Un changement, un sujet.** Expliquez le *pourquoi*, pas seulement le *quoi*.
- **Un comportement nouveau arrive avec son test**, et un module du noyau avec son appelant.

Pour comprendre ce que fait Glucose : le [README](../README.md) et le [guide](../GUIDE.md). La
documentation d'ingénierie (le carnet de bord, les décisions) est privée.

## Qui relit le code

Glucose est écrit par une personne et des IA (Claude, d'Anthropic : chaque commit le signe).
**Aucun changement n'est relu par une seconde personne** : GitHub et OpenSSF Scorecard le comptent
(« Code-Review » : 0), et c'est vrai. On ne fera pas semblant — approuver soi-même ses propres
changements ne serait pas une relecture.

Ce qui en tient lieu, sans la remplacer :

- **Chaque garde a son épreuve, et chaque épreuve est sabotée** : on casse ce qu'elle garde et on
  exige qu'elle tombe (`outils/saboter.py`, les cas dans `outils/sabotages/`). Une épreuve qui ne
  tombe pas est aveugle.
- **La CI sur chaque système** : Windows, Mac (Intel et puce Apple), Linux et ses paquets,
  Android ; `cargo deny` sur les dépendances ; CodeQL et Scorecard.
- **Le fuzz** de ce qui lit des octets venus d'ailleurs (`fuzz/`) : documents, images, réseau.
- **Des relectures du dépôt entier** par une IA qui ne l'a jamais vu.

Ce n'est pas un second regard humain. Si vous voulez relire, vous êtes le bienvenu : une issue
suffit, même pour une seule ligne.

## Code de conduite

Ce projet suit un [code de conduite](CODE_OF_CONDUCT.md). En participant, vous vous engagez à
le respecter.
