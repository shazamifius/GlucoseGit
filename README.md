<div align="center">

# Glucose

### Une feuille noire, sans bord, pour penser en images et en texte.

**Natif. Écrit en Rust. Sans navigateur. Fluide sur n'importe quelle machine.**

[**Télécharger**](#télécharger) · [Guide](GUIDE.md) · [Où va Glucose](OU-VA-GLUCOSE.md) · [Défauts connus](DEFAUTS-CONNUS.md) · [Le format des fichiers](FORMAT.md) · [Discussions](https://github.com/shazamifius/GlucoseGit/discussions) · [Signaler un bug](https://github.com/shazamifius/GlucoseGit/issues/new/choose) · [Soutenir](#contribuer-soutenir)

<a href="https://github.com/shazamifius/GlucoseGit/actions/workflows/ci.yml"><img src="https://github.com/shazamifius/GlucoseGit/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI : formatage, clippy strict, épreuves sous Linux, Windows et macOS"></a>
<a href="https://github.com/shazamifius/GlucoseGit/actions/workflows/codeql.yml"><img src="https://github.com/shazamifius/GlucoseGit/actions/workflows/codeql.yml/badge.svg?branch=main" alt="CodeQL : analyse de sécurité du code"></a>
<a href="https://github.com/shazamifius/GlucoseGit/actions/workflows/securite.yml"><img src="https://github.com/shazamifius/GlucoseGit/actions/workflows/securite.yml/badge.svg?branch=main" alt="Sécurité : audit des dépendances"></a>

<br>

<img src=".github/images/carte-de-wikipedia.webp" alt="Glucose : les cent articles vitaux de Wikipédia, rangés en régions colorées sur un canevas noir" width="100%">

<sub>Les cent articles vitaux de Wikipédia, posés par une IA dans des membranes — « Eau » et « Hydrogène » en entier. Une carte lisible par un humain **et** par une machine.</sub>

</div>

<br>

<div align="center">
<img src=".github/images/une-etude.png" alt="Glucose : une étude en trois membranes — observer, comprendre, vérifier — reliées par des flèches qui disent leur relation, avec une formule LaTeX et des post-it" width="100%">

<sub>Une petite étude, pas à pas : trois membranes, des flèches qui disent *pourquoi*, une formule, des post-it. Ce que vous voyez ici, une IA peut le lire et y écrire.</sub>
</div>

## En une phrase

Vous posez ce qui aide à penser — photos, vidéos, textes, formules, notes — et vous **reliez** : une
flèche dit *pourquoi* deux choses vont ensemble, une membrane les regroupe, un dossier ouvre un autre
canevas. On zoome pour le détail, on dézoome pour la forme d'ensemble. Rien n'est jamais « hors
page ».

Glucose sert à monter un moodboard, préparer du concept art, découper un storyboard, démêler un sujet
d'étude, ranger mille images. Son horizon : une carte si grande qu'on y met Wikipédia entière, et
qu'une IA peut parcourir comme vous.

> [!NOTE]
> **Glucose 2 est une bêta.** C'est Glucose réécrit en Rust. La version 1 (Tauri), si vous l'avez,
> propose d'elle-même de passer à la 2 (pas sur un Mac : il faut la télécharger), et vos documents s'y ouvrent sans être réécrits. Ce README
> décrit la branche `main` : la dernière bêta publiée peut avoir quelques jours de retard sur lui.
> Chaque bêta est publiée comme une version ordinaire, non comme une « préversion » : c'est voulu. Glucose
> se met à jour vers la dernière version ordinaire, et GitHub n'y compte jamais une préversion.

## Ce qui le distingue

| | | ce qui est mesuré |
|---|---|---|
| **Fluide, toujours** | la vue bouge à la cadence de l'écran, quoi qu'il se passe : une action lourde se fait par tranches, pour ne pas geler l'image (les exceptions connues sont dans les [défauts connus](DEFAUTS-CONNUS.md)). À l'arrêt, tout est net — le texte aussi, à tout zoom. | 8 000 photos sur la carte intégrée d'un portable de 2017 (Intel UHD 620) : 4,9 ms par image en vol, 9,7 ms en zoom, quand un écran à 60 Hz en laisse 16,7 ; 1 000 photos de 12 Mpx ouvertes ici : 99 images sur 100 sous 4 ms, la première à 74 ms. Sans carte graphique, 600 photos, sur les machines de GitHub (quatre fils) : en zoom, 99 images sur 100 sous 13 ms sous Linux, sous 20 ms sous Windows ; jamais regardé à l'écran d'une telle machine. |
| **Aucune machine exclue** | un vieux PC, une machine sans carte graphique, un téléphone. Deux moteurs, le processeur et la carte graphique, chacun sa voie ; Glucose se place là où il reste de la place, pour ne jamais gêner Blender ou Photoshop ouverts à côté. | essayé à l'écran : un PC Windows (Intel Arc 140T et RTX 5070), un portable de 2017 (i7-8550U, 7,6 Go, Intel UHD 620), un PC sous Linux (RTX 4070 SUPER), un téléphone Android. La voie du processeur seul est mesurée sur les machines de GitHub, qui n'ont qu'elle ; le Mac, par la vérification automatique seulement. |
| **Vos données d'abord** | chaque geste est enregistré, sans figer l'écran ; le document survit à un plantage, texte en cours compris ; `Ctrl+Z` défait tout ; la **Time Machine** (`Ctrl+H`) remonte le temps geste par geste. | Glucose tué au milieu d'une saisie : le texte tapé revient jusqu'à la dernière lettre enregistrée (une épreuve, par la vraie application) ; le « singe » joue au hasard et vérifie après chaque geste que rien ne casse. À deux, un texte récrit des deux côtés au même moment garde d'habitude ses deux versions, côte à côte. Limite connue : pour un autre champ (une couleur, une place…), une seule valeur l'emporte — celui dont la valeur est remplacée l'apprend par une phrase, et la Time Machine la garde ; deux champs différents restent tous les deux, en direct comme au retour d'une absence. |
| **Lisible par une IA** | une IA lit et écrit votre document par la même porte que vous (MCP), voit ce qui a changé, qui a écrit quoi et quand — et chaque geste d'une IA s'annule d'un `Ctrl+Z`. | 24 outils à la porte, chacun avec son geste en face pour vous, une table que deux épreuves tiennent ; le `Ctrl+Z` d'un geste d'IA, éprouvé. |
| **L'interface s'efface** | monochrome et plate. **La couleur appartient à ce que vous posez.** | un choix, pas une mesure. |

Les commandes pour refaire ces mesures chez vous : [Mesuré, pas affirmé](#mesuré-pas-affirmé).

## Ce qu'on y fait

Tout ce qui change le document s'annule par `Ctrl+Z`. Le détail, touche par touche : le [guide](GUIDE.md).

| | |
|---|---|
| **Naviguer** | zoom sous le curseur ou au clavier, pavé tactile (pincement compris), `F` cadre la sélection et `Alt+F` tout, `Alt+Z` revient d'où la vue est partie, signets de vue, minicarte, onglets |
| **Chercher** | `Ctrl+F` dans tout le document, sans majuscules ni accents |
| **Images** | PNG, JPEG, WebP, GIF, BMP, HEIC ; coller, glisser-déposer — depuis un navigateur aussi —, les copier vers une autre application ; rotation, recadrage, opacité, niveaux de gris, pixels nets ; `Ctrl+B` retire les bordures d'un lot |
| **Vidéos** | lues par les lecteurs du système, avec boucle, son et vitesse ; une vidéo gardée à côté a son affiche, qui voyage avec son bloc |
| **Texte** | Markdown, tableaux, liens, formules LaTeX nettes à tout zoom, post-it, émojis en couleur |
| **Relier** | flèches droites, courbes ou pliées qui contournent ce qu'elles croisent ; six relations ; une flèche peut partir d'une phrase précise et arriver à une autre |
| **Organiser** | membranes qui emportent leur contenu (`Ctrl+G` en entoure la sélection), dossiers, domaines qui traversent les fichiers ; **aligner, distribuer, normaliser**, arranger par nom, par ordre d'ajout, au hasard — un rangement cherche sa place et ne recouvre rien |
| **Storyboard** | des cases qui se remplissent, numérotées, des champs sous les cases, la lecture, l'export en planches (PDF ou PNG) |
| **Exporter** | `Ctrl+E` : image PNG, Markdown, SVG ou page web, selon le nom donné |
| **Travailler à plusieurs** | un document partagé par codes (lecteur ou éditeur), les mains simultanées donnent le même document chez tous |
| **Régler l'interface** | les couleurs, les tiroirs, les raccourcis sont des données : un **preset** est l'interface entière (celui de Glucose, celui de PureRef) |
| **Le téléphone** | Android : le même Glucose, pensé pour les doigts — gestes tactiles, presse-papiers, « Ajouter des images et des vidéos… », « Ajouter des fichiers… », « Partager → Glucose » depuis toute application, tous vos documents à portée de `Ctrl+O` |

### Avec une IA

**MCP** est la prise commune par laquelle une IA se sert d'un logiciel. Glucose a cette prise : votre IA lit le document et y
écrit, par la même porte que vos mains. [Comment la brancher](GUIDE.md#donner-un-accès-à-une-ia). Chaque outil est aussi une commande du terminal :

```bash
glucose lire                       # le sommaire du tableau
glucose chercher eau               # comme Ctrl+F, pour la machine
glucose poser-texte "une idée"     # un bloc de plus, qu'un Ctrl+Z défait
```

Une IA voit une photo du tableau, lit un bloc et ses flèches d'un coup, sait ce qui a changé dans un
texte et qui l'a écrit ; elle pose sans rien chevaucher, et ses écrits se retrouvent dans la Time
Machine, à son nom.

## Télécharger

Sur la page [**Releases**](https://github.com/shazamifius/GlucoseGit/releases) : chaque fichier porte
la signature de Glucose, qu'il vérifie avant d'installer une mise à jour. Ce n'est pas encore celle que
Windows reconnaît (plus bas).

| système | fichier |
|---|---|
| Windows 10 et 11 | `Glucose_…_x64-setup.exe` — installé pour vous seul, sans droits d'administrateur |
| Linux, toute distribution | `Glucose_…_amd64.AppImage` |
| Debian, Ubuntu | `Glucose_…_amd64.deb` |
| Fedora | `Glucose-…x86_64.rpm` |
| NixOS | `nix run --refresh github:shazamifius/GlucoseGit` — la dernière version publiée, sans rien compiler ; sans `--refresh`, Nix peut relancer pendant une heure celle qu'il a déjà prise. Le code du jour, compilé chez vous : `github:shazamifius/GlucoseGit#glucose` |
| macOS, **à l'essai** | `Glucose_…_mac.zip`, pour les puces Apple et Intel. macOS arrête la première ouverture ; la page de la version dit les trois pas. Des Mac de GitHub l'ont ouvert, personne encore à la main : [dites-nous ce que vous voyez](https://github.com/shazamifius/GlucoseGit/discussions) |
| Android | `Glucose_…_android.apk` — à installer **par-dessus** l'ancien, jamais après l'avoir désinstallé : vos documents vivent dans l'application. Pour en garder une copie ailleurs : la flèche au bord gauche › « Réglages » (dans l'interface neuve : le nom du document › « Réglages ») › « Garder mes documents hors de Glucose… » |

Si Nix répond « experimental Nix feature 'nix-command' is disabled » (un NixOS ou un
Nix neuf, sur n'importe quelle distribution) :

```
nix --extra-experimental-features 'nix-command flakes' run --refresh github:shazamifius/GlucoseGit
```

**Sous Windows, un avertissement peut paraître** (« Windows a protégé votre ordinateur »). Il dit que
Windows ne connaît pas l'éditeur : Glucose n'a pas encore la signature que Windows reconnaît, qui passe par
un certificat. Il ne dit pas que le fichier est dangereux, ni qu'il est sûr. **Avant de passer outre,
vérifiez le fichier** : chaque version porte une preuve publique qu'elle a été construite par GitHub, depuis
ce dépôt. Avec l'[outil de GitHub](https://cli.github.com), connecté à un compte :

```
gh attestation verify Glucose_…_x64-setup.exe --repo shazamifius/GlucoseGit
```

Un fichier changé d'un seul octet est refusé. S'il est accepté : « Informations complémentaires », puis
« Exécuter quand même ». Sur le poste d'une institution, demandez d'abord à votre service informatique : la
page [**Pour une institution**](INSTITUTION.md) est écrite pour lui.

**Pas encore** : l'iPad, et Linux sur une puce ARM. **Mettez à jour toutes vos machines à la fois** : un document écrit par une version
récente est refusé par une plus ancienne (« ce document vient d'une version plus récente ») — rien
n'est perdu, il s'ouvre dès la mise à jour.

## Ce qui manque encore

**Un lecteur d'écran ne lit rien de Glucose** : une personne aveugle ne peut pas s'en servir. Glucose dessine
lui-même sa fenêtre et n'en dit encore rien au système. Aucune norme d'accessibilité (RGAA, WCAG) n'a été vérifiée.

Une IA qui tourne sur votre machine (celle du tiroir est chez Google, avec votre clé), la vue de tous les domaines ensemble (Trans-domaines) ; des plugins, seule la première
forme existe : un preset posé sur GitHub, qui s'installe par son adresse. Les vidéos sous Windows et sur le Mac sont éprouvées par la vérification
automatique seulement : dites-nous si elles marchent chez vous. Les boutons qui ne font rien encore
le disent eux-mêmes ; aucun ne fait semblant.

Ce qui vient, et dans quel ordre : [**Où va Glucose**](OU-VA-GLUCOSE.md). Ce qui ne marche pas comme il faut,
et quoi faire en attendant : [**Défauts connus**](DEFAUTS-CONNUS.md).

## Mesuré, pas affirmé

| | mesure | pour la refaire |
|---|---|---|
| **Dix millions de nœuds** | 362 Mo en mémoire (avant l'index spatial), bâtis en 192 ms ; ce que montre l'écran, retrouvé en 0,13 µs *(16/12/2026, Ryzen 5 7600X)*. Des nœuds fabriqués en mémoire, pas un document de dix millions de photos ouvert | `cargo run --release -p glucose-core --example bench_arena -- 10000000 arene` |
| **8 000 photos à l'écran**, Intel UHD 620 | un vol de caméra à 4,9 ms par image, un zoom à 9,7 ms *(7/11/2026)* | `outils/banc_hors_ecran.sh` |
| **429 photos, écran 2560 × 1600** | processeur : 4,2 à 6,3 ms, pixelisé ; carte intégrée : 1,22 ms, net ; carte dédiée : 0,26 ms, net *(21/09/2026)* | `cargo run --release -p glucose-desktop --example bench_voie_gpu` |
| **Épreuves** | plus de 8 500 *(02/01/2027)* ; chaque garde est sabotée exprès pour vérifier que son épreuve tombe ; un « singe » joue Glucose au hasard (seul et à deux) et vérifie après chaque geste que rien ne casse. Avant chaque publication, elles tournent sous Windows, Linux et un Mac Intel ; le noyau se compile pour Android et le web, l'APK et le paquet NixOS se construisent ; une version ne se publie pas sur un commit où elles ne sont pas toutes vertes. Un Mac à puce Apple les joue aussi, à part : GitHub n'en prête pas toujours un, et la publication ne l'attend pas | `cargo test --workspace` |

## Les dépendances, telles qu'elles sont

Glucose vise, à terme, **zéro dépendance** : une application que n'importe qui peut lire et forker.
Aujourd'hui, il en prend une quand il ne peut pas faire sans, et chacune se défend par écrit.

- **`glucose-core`, le noyau** — le modèle, la géométrie, le journal, le format de fichier, le
  texte : **aucune dépendance**, la bibliothèque standard seule.
- **`glucose-math`, les formules** : `katex-rs`.
- **`glucose-desktop`, l'application** : la fenêtre (`winit`), la carte graphique (`wgpu`, qui
  parle Vulkan, Metal, Direct3D et OpenGL), le dessin au processeur (`tiny-skia`, `softbuffer`),
  la lecture des polices (`ttf-parser`), les images (`image`, `png`), la signature des mises à jour
  (`minisign-verify`), les dialogues et le presse-papiers des bureaux (`rfd`, `arboard`), le réseau
  hors de Windows (`ureq`, par `rustls`), et ce que chaque système demande pour lui parler
  (`windows`, `x11rb`, `wayland-client`, `libc`).

Avec ce qu'elles tirent elles-mêmes, l'application compile **190 caisses sous Linux, 147 sous
Windows, 165 sous macOS et 168 sous Android**, les trois nôtres comprises (23/12/2026 ; `cargo tree -p
glucose-desktop -e normal --target <système>`, chaque caisse comptée une fois). Le chemin vers zéro est long ; il est mesuré, pas caché.

## Compiler soi-même

Il faut [Rust](https://rustup.rs) 1.98 ou plus récent (`rust-version` dans `Cargo.toml`, que la CI
vérifie) et un compilateur C :

```bash
git clone https://github.com/shazamifius/GlucoseGit.git
cd GlucoseGit
cargo run -p glucose-desktop --release
```

Le programme compilé s'appelle `target/release/glucose-desktop` : c'est lui que les paquets
installent sous le nom `glucose`. Les commandes du terminal (`glucose lire`…) s'écrivent donc
`glucose-desktop lire`…, tant qu'on ne l'a pas installé.

Sous Linux, rien d'autre à la compilation : Wayland, X11, Vulkan et OpenGL sont ouverts au
lancement, s'ils sont là. Les dialogues de fichiers passent par le portail du bureau
(`xdg-desktop-portal`). Sous NixOS, `nix develop` donne tout ce qu'il faut.

```
crates/
├── glucose-core/      le noyau : modèle, géométrie, journal, format de fichier, texte
├── glucose-math/      les formules LaTeX, en géométrie
├── glucose-desktop/   l'application : fenêtre, les deux voies de rendu, les systèmes, la mise à jour
└── glucose-android/   l'entrée d'Android
```

- **`glucose-core`** décide : ce qu'est un document, ce que fait un geste, comment il s'annule, comment il
  s'écrit sur le disque. Il ne connaît ni l'écran, ni le réseau, ni le système.
- **`glucose-math`** transforme une formule LaTeX en traits et en lettres placés.
- **`glucose-desktop`** montre et relie : la fenêtre, le dessin (`renderer/`, `present/`), les gestes
  (`interactions/`), l'interface (`ui/`), le disque (`persist/`), les IA (`agents/`) et tout ce qui parle au
  système et au réseau (`plateforme/`).
- **`glucose-android`** lance la même application sur un téléphone ; ce qu'Android demande en Java est dans
  `android/`.

À côté : `outils/porte/` et `outils/telemetrie/` sont le code des deux serveurs, `fuzz/` celui des essais au
hasard.

## Sécurité et vie privée

- **Une faille** se signale en privé : [la politique de sécurité](.github/SECURITY.md) dit comment, et ce qui
  se connecte à Internet.
- **De lui-même, Glucose demande une seule chose à internet** : à GitHub, s'il existe une version plus récente. Au
  lancement, puis au plus une fois par heure quand vous y revenez. Cela se coupe dans « Réglages… ». Le reste vient de vous :
  un partage ou un accès d'IA que vous laissez ouvert se relie aussi, à chaque lancement.
- **Le journal technique**, éteint tant qu'on ne l'accepte pas : [`TELEMETRIE.md`](TELEMETRIE.md).
- **L'IA du tiroir** envoie à Google toute la conversation et ce qu'elle a lu du document :
  [ce qui part](GUIDE.md#parler-à-lia-du-tiroir).
- **Un parc de machines** : ce qui sort, comment le couper, comment vérifier un fichier, ce que nous ne
  garantissons pas — [**Pour une institution**](INSTITUTION.md).

## Glucose 1 (Tauri)

La première version (React et TypeScript dans une fenêtre Tauri) est figée sur la branche
[`tauri-v1.0.1`](https://github.com/shazamifius/GlucoseGit/tree/tauri-v1.0.1). Ses installeurs
restent dans les [Releases](https://github.com/shazamifius/GlucoseGit/releases), jusqu'à
`v1.0.2-beta.1`.

## Contribuer, soutenir

Une idée, une question : les [Discussions](https://github.com/shazamifius/GlucoseGit/discussions).
Un bug : une [issue](https://github.com/shazamifius/GlucoseGit/issues/new/choose). Pour le code :
[`CONTRIBUTING.md`](.github/CONTRIBUTING.md). Pour le faire avancer :
[GitHub Sponsors](https://github.com/sponsors/shazamifius) ou [Ko-fi](https://ko-fi.com/shazamifius).

## Licence

[MIT](LICENSE) : utilisation, modification et redistribution libres.

Le texte vu de près est dessiné par la carte graphique selon l'algorithme **Slug** d'Eric Lengyel
(brevet versé au domaine public le 17/03/2026 ; nuanceurs de référence © 2017 Eric Lengyel, licence
MIT) : sa loi est transcrite dans `crates/glucose-core/src/courbes/couverture.rs` et
`crates/glucose-desktop/src/present/formes_gpu/formes.wgsl`
([sa licence](crates/glucose-desktop/src/present/formes_gpu/LICENSE-Slug.txt)).

Les lettres se dessinent d'après **fontdue** (© 2019 Joe C, licence Zlib), récrit et réduit à ce que nos
polices demandent : `crates/glucose-desktop/src/typography/fonte.rs`
([sa licence](crates/glucose-desktop/assets/LICENSE-fontdue.txt)).

Les émojis sont les dessins de **Twemoji** (© 2019-2026 Twitter, Inc et ses contributeurs,
[`jdecked/twemoji`](https://github.com/jdecked/twemoji), licence
[CC-BY 4.0](https://creativecommons.org/licenses/by/4.0/)), convertis par nous en police COLRv0,
mis aux mesures de Noto Emoji, avec une seconde palette pour les fonds sombres où les 34 dessins
qu'aucune couleur n'y montrerait sont éclaircis (`outils/emojis/`,
[leur licence](crates/glucose-desktop/assets/LICENSE-Twemoji-graphics.txt)) ; ce que Twemoji n'a
pas vient de Noto Emoji (SIL Open Font License 1.1).
