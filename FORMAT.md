# Le format des fichiers `.glucose`

Cette page décrit un document Glucose assez précisément pour le relire **sans notre code**. Si Glucose s'arrêtait
demain, elle suffirait à retrouver vos textes, vos images, leurs places et leurs liens.

*Conteneur 2 à 4, schéma 1 à 17. Vérifiée sur le code du 30 décembre 2026.*

À côté : [`exemple.glucose`](outils/format/exemple.glucose), un petit document écrit par Glucose, et
[`lire_glucose.py`](outils/format/lire_glucose.py), un lecteur en Python écrit d'après cette page seule. Il n'a besoin que de
Python : `python3 lire_glucose.py exemple.glucose` écrit le document en JSON, et `--images DOSSIER` en sort les images.

Pour éprouver un lecteur : `essai-schema-6.glucose`, `-7`, `-10`, `-11` et `-17`, dans le même dossier. Le même petit document,
chacun au schéma de son nom, avec un storyboard, une image recadrée, et les octets de cette image dans la base ; le dernier porte
aussi des champs de réserve.

## En bref

Un fichier a deux parties, à la suite :

1. **la base** : un document entier, à un moment donné, et ses images ;
2. **la queue** : tout ce qui a été fait depuis, geste après geste. Glucose n'écrit qu'à la fin du fichier.

Pour retrouver le document : lire la base, puis rejouer la queue dans l'ordre. **La base seule est périmée**, parfois
presque vide : ne vous y arrêtez pas.

Rien n'est chiffré, ni compressé (une image garde ses propres octets : PNG, JPEG…).

## Les briques

| écrit ici | sur le disque |
|---|---|
| `u8`, `u16`, `u32`, `u64`, `i32`, `i64` | petit-boutiste (l'octet le plus léger d'abord) |
| `f64` | 8 octets, IEEE 754, petit-boutiste ; jamais `NaN` ni l'infini |
| `compte` | entier sans signe en LEB128 : 7 bits par octet, le plus léger d'abord ; le bit 0x80 dit « encore un octet » ; 10 octets au plus |
| `texte` | un `compte` d'octets, puis de l'UTF-8 |
| `oui/non` | un octet, 0 ou 1 ; dans un document, autre chose est une erreur, comme pour l'octet de `T?` |
| `T?` | un octet : 0, absent ; 1, suivi de `T` |
| `[T]` | un `compte`, puis autant de `T` |
| `empreinte` | 32 octets, un SHA-256 |

Un instant est un `i64`, en millisecondes depuis le 1ᵉʳ janvier 1970 (UTC). Une place est en unités du canevas,
l'origine en haut à gauche, `y` vers le bas. Une couleur est un texte (`#3b82f6`).

## La base

```text
EN-TÊTE, 16 octets
   0..8    « GLUCOSE » puis 0x1a
   8..10   u16   version du conteneur : 2, 3 ou 4
  10..12   u16   si la version est 4 : le plus haut schéma écrit dans ce fichier ; sinon 0
  12..16   u32   N, le nombre de sections

TABLE, N fois 56 octets
   0..1    u8    nature : 1 manifeste, 2 document, 3 image, 4 réservée
   1..8          zéros
   8..16   u64   où commence le contenu, depuis le début du fichier
  16..24   u64   sa longueur
  24..56         son empreinte

CONTENUS, à la suite
```

Une nature inconnue se saute. **La base finit** là où finit la section qui va le plus loin : la queue commence là.

* **Il faut un manifeste et un document** ; sans l'un des deux, refusez. En double, le premier de la table compte. De deux images de
  même empreinte, la dernière.
* L'ordre des lignes ne dit rien d'autre. Des octets entre deux contenus ne sont à personne.
* **L'empreinte est celle du contenu seul.** Fausse sur le manifeste ou le document, refusez ; sur une image, dites-la manquante.
* **Pour écrire** : un manifeste, un document, une section par image différente ; les contenus à la suite, dans l'ordre de la table,
  sans trou ni recouvrement ; les zéros à zéro. Une base écrite autrement peut être refusée.

**Refusez** un conteneur plus récent que 4, ou un schéma plus récent que 17 : le fichier dit alors des choses que
cette page ne connaît pas. Refusez aussi un conteneur 2 ou 3 dont le mot suivant n'est pas 0.

**Le manifeste** :

```text
schéma du document   u16
nom du projet        texte
écrit le             i64
images               [ clé: texte, empreinte, taille: u64 ]
```

Une image du document porte une **clé** (son `source`). Le manifeste, puis la queue, relient chaque clé à une empreinte ;
l'empreinte mène aux octets : une section de nature 3, ou un objet de la queue. Deux clés peuvent mener aux mêmes octets ; une
clé reliée deux fois suit son dernier lien. Des octets qu'aucun lien ne nomme ne sont à aucune image du document.

## La queue

Des entrées, l'une derrière l'autre, jusqu'à la fin du fichier :

```text
   0..1    u8    nature
   1..4          zéros
   4..8    u32   longueur L du contenu
   8..16         la somme, 8 octets
  16..16+L       le contenu
```

**La somme enchaîne chaque entrée à la précédente** :

```text
somme(0) = les 8 premiers octets de SHA-256( la table de la base, ses N × 56 octets )
somme(k) = les 8 premiers octets de SHA-256( somme(k−1) ‖ nature ‖ L en u32 ‖ H )
```

`H` est le SHA-256 du contenu ; pour un objet (nature 1), c'est l'empreinte que ses 32 premiers octets annoncent.

Une entrée dont la somme est fausse marque la fin : une écriture a été coupée là. Ce qui précède est intact. *(Glucose
sait aussi enjamber une entrée abîmée au milieu : si la suivante se vérifie avec la somme **écrite** dans l'entrée
abîmée, seule celle-ci est perdue. Un lecteur simple peut s'en passer.)*

| nature | nom | contenu |
|---|---|---|
| 1 | objet | `empreinte`, puis les octets de l'image |
| 2 | geste | `schéma: u16`, `instant: i64`, `auteur: u64`, `[édition]` |
| 3 | instantané | `schéma: u16`, puis un **document** entier |
| 4 | jalon | `instant: i64`, `genre: u8` (0 nommé, 1 enregistrement), `nom: texte` |
| 5 | lien | `clé: texte`, `empreinte` |
| 6 | vue | `tableau actif: texte`, `[ tableau: texte, caméra, signets ]` |
| 0x81 | auteur | `auteur: u64`, `est une IA: oui/non`, `nom: texte` |
| 0x82 | note | `instant: i64`, `auteur: u64`, `rang du geste: u64`, `texte`, puis, s'il reste des octets, `[nœud: texte]` |
| 0x83 | retrait | `instant: i64`, `auteur: u64`, `rang du geste: u64`, `instant de la note: i64`, `retirée: u8` |
| 0x84 | largeurs | `[ membrane: texte, part de l'écran: f64 ]` |
| 0x85 | nom | `clé: texte`, `nom: texte` : le fichier d'où vient cette image, que sa clé ne dit pas |
| 0x86 | origine | `mots: u64` (FNV-1a de leurs octets UTF-8), puis un auteur comme en 0x81 : ces mots, collés d'un autre document, sont d'une IA d'internet ; s'écrit avant le geste qui les pose |
| 0x87 | arrivée | `instant: i64` |

Un octet qui dit une sorte (celle d'une annotation, d'une relation, d'un jalon…) et que cette page ne nomme pas est une erreur : ne
le remplacez pas par une valeur ordinaire. Dans un geste, l'erreur ne touche que lui, et le rejeu s'arrête là ; ailleurs, Glucose
refuse le fichier.

Les trois octets « zéros » d'une entrée sont à zéro : autrement, la queue s'arrête là, comme pour une somme fausse.

**Une nature inconnue de 0x80 ou plus se saute** : elle ne change pas le document. Une nature inconnue plus petite
interdit d'aller plus loin.

**Rejouer** : partir du document de la base ; un **instantané** le remplace entier ; un **geste** applique ses éditions
dans l'ordre ; une **vue** pose la caméra et les signets de chaque tableau qu'elle nomme, et le tableau actif. Un tableau
qu'elle nomme et qui n'existe pas s'ignore. Pour aller
vite, on part du dernier instantané. Pour l'état d'hier, on s'arrête au geste voulu.

**Un instantané ne remplace que le document**, sa caméra et ses signets compris. Ce que la queue a dit à côté reste : les liens, les
objets, les auteurs, les notes, les jalons, les largeurs, les noms, l'arrivée. Partir du dernier instantané demande donc de lire quand même
toute la queue ; on ne saute que l'application des gestes et des vues d'avant lui. Un geste refusé avant lui n'arrête plus rien.

Les **largeurs** disent, pour chaque membrane, la part de l'écran que prennent ses rideaux, telle qu'on l'a tirée : chaque
entrée les dit toutes, la dernière vaut. Sans elle, c'est la part que dit la fiche du premier rideau. Un auteur déclaré deux
fois est tel que sa dernière entrée le dit.

L'**arrivée** dit quand on a rejoint le document partagé d'un autre ; la première vaut. Un geste daté de cet instant ou d'avant
s'est fait avant qu'on arrive : son heure est celle où il a été reçu, pas celle où il s'est fait.

Le **rang du geste** d'une note ou d'un retrait compte les seuls gestes (nature 2), à partir de zéro. Il les compte tous depuis le début
du fichier, ceux d'avant un instantané compris. Un retrait désigne sa note par
son auteur, ce rang et son instant ; le dernier dit si elle est retirée.

Un auteur que rien ne déclare est l'utilisateur, sur un de ses lancements de Glucose. Le nom d'un auteur est ce qu'il a
dit de lui : une attribution, pas une signature.

### Les éditions d'un geste

Un `u8` dit la sorte, puis :

| | sorte | contenu |
|---|---|---|
| 0 | image | `tableau: texte`, case de **image** |
| 1 | annotation | `tableau: texte`, case de **annotation** |
| 2 | dossier | `tableau: texte`, case de **dossier** |
| 3 | case de storyboard | `tableau: texte`, case de **panneau** |
| 4 | zones | `tableau: texte`, `[zone]` avant, `[zone]` après |
| 5 | nom d'un tableau | `tableau: texte`, avant: `texte`, après: `texte` |
| 6 | déplacement | voir plus bas |
| 7 | tableau | case de **tableau** |
| 8 | domaine | case de **domaine** |
| 9 | preset | case de **preset** |
| 10 | nom du projet | avant: `texte`, après: `texte` |
| 11 | tableau actif | avant: `texte`, après: `texte` |
| 12 | ordre des tableaux | `[texte]` avant, `[texte]` après : les identifiants |
| 13 | storyboard | `tableau: texte`, case de **storyboard** (aux schémas 3 et 4 : l'avant et l'après sans rang ; c'est le rang 0) |

**Une case** : `rang: compte`, `avant: T?`, puis l'après. Le rang est une place dans la liste du tableau, à partir de zéro,
au moment du geste.

* pas d'avant, un après : insérer à ce rang ;
* un avant, pas d'après : retirer ;
* les deux : remplacer.

**Ce qui doit tomber juste** : l'insertion refuse un rang plus grand que la longueur de la liste ; le retrait et le
remplacement refusent un rang où ne se trouve pas l'élément que nomme l'avant. Seul son **`id`** se compare, pas le reste.
Les zones, les noms et le tableau actif se remplacent sans regarder l'avant. L'ordre des tableaux doit les nommer tous, une fois.

**Un geste s'applique entier, ou pas du tout** : si une de ses éditions est refusée, ou vise un tableau absent, les
précédentes se défont, et **le rejeu s'arrête là** : les gestes d'après supposent celui-ci. Glucose ouvre alors le document dans
son dernier état juste, et le dit. Un instantané plus loin dans la queue remet tout à jour : on repart de lui.

**L'après** commence par un octet : 0, absent ; 1, un `T` entier ; **2, une différence** (schéma 16) : la longueur de
l'après en octets (`compte`), puis des pas jusqu'à l'atteindre. Un pas est un `compte` `p`, et `n = p >> 1` :

* `p` pair : `n` octets neufs suivent ;
* `p` impair : un `compte` suit, le décalage d'où copier `n` octets **dans les octets de l'avant**, tels qu'ils
  sont écrits juste devant (sans leur octet « présent »).

Les octets ainsi refaits se lisent comme un `T`, en entier. Un pas de longueur nulle, ou une copie qui sort de l'avant, est une
erreur.

**Un déplacement** : `tableau: texte`, `dx: f64`, `dy: f64`, les rangs des images, des annotations et des dossiers
(trois `[compte]`), puis `[ rang: compte, bouts: u8 ]` pour les flèches dont les bouts suivent un nœud (1 : l'origine, 2 : la
cible, 3 : les deux). **Leurs points de passage ne bougent pas**, même à 3. Une flèche citée parmi les annotations bouge entière, points de
passage compris. Les rangs sont ceux d'avant le geste ; un rang hors de sa liste refuse le geste. *(Glucose n'écrit ni 0, ni deux fois le même
rang ; en lisant, il ignore les autres bits, et applique deux fois ce qui est cité deux fois.)*

## Le document

Les champs se suivent, sans nom ni séparateur, dans cet ordre exact. **« dès 7 ( … ) »** : les champs entre ces
parenthèses, et eux seuls, n'existent que si le schéma est 7 ou plus ; ce qui suit la parenthèse existe toujours. Le schéma
est celui du manifeste pour la base, et celui que porte chaque geste ou instantané pour lui.

**Où est un nœud** : `x` et `y` sont le **centre** d'une image ; pour tout le reste (texte, post-it, membrane, dossier,
panneau, zone), le **coin en haut à gauche**, la largeur allant à droite et la hauteur vers le bas. Une flèche va de
(`x`, `y`) à (`x2`, `y2`).

**document** : `version: texte`, `nom: texte`, `[tableau]`, `tableau actif: texte`, `[preset]`, `[domaine]`,
`adresse de partage: texte?`, `adresse des images: texte?`, `créé: i64`, `changé: i64`

**tableau** : `id: texte`, `nom: texte`, `[image]`, `[annotation]`, `[dossier]`, `[panneau]`, `[zone]`, `caméra`,
`signets`, `créé: i64`, `changé: i64`, puis ses storyboards : `[storyboard]` dès 5 ; `storyboard?` aux schémas 3 et 4 ;
rien avant

**caméra** : `x: f64`, `y: f64`, `échelle: f64` ; un point du canevas se voit, en pixels, en `point × échelle + (x, y)` ·
**signets** : `[ nom: texte, caméra ]`

**image** :
`id: texte`, `membrane: texte?`, `référence?`, `source: texte?`, `x`, `y`, `largeur`, `hauteur`, `rotation` (cinq `f64`,
la rotation en radians), `verrouillée: oui/non`, `étiquettes: [texte]`, `case: texte?`, `adresse web: texte?`,
`largeur d'origine: f64`, `hauteur d'origine: f64`, `vidéo: oui/non`, dès 2 (le recadrage, quatre `f64` : gauche, haut,
droite, bas, la part de l'original retirée à chaque bord, de 0 à 1), `ajustement: texte?`, `[poids]`, `miroir de: texte?`, `date?`,
dès 6 (`retournée: oui/non`), dès 7 (`joue seule: oui/non`, `gardée à côté: oui/non`), dès 8 (`affiche: texte?`, la clé
d'une autre image), dès 13 (`pixels nets: oui/non`), dès 14 (`en gris: oui/non`), dès 15 (`opacité: u8`),
dès 17 (`réserve`)

**référence** : un `u8` ; 0 : `sha256: texte`, `type: texte`, `taille: u64?` ; 1 : `adresse: texte`, `sha256: texte?`,
`taille: u64?`

**annotation** : un `u8` dit laquelle. Chacune finit, dès 17, par une `réserve`.

* **0, un texte** (Markdown) : `id: texte`, `x: f64`, `y: f64`, `largeur: f64?`, `hauteur: f64?`, `texte`, `corps: f64?`,
  `couleur: texte?`, `curseur: compte?`, `fichier d'origine: texte?`, `membrane: texte?`, `[poids]`, `miroir de: texte?`,
  `date?`, dès 9 (`largeur libre: oui/non`)
* **1, un post-it** : `id: texte`, `x: f64`, `y: f64`, `largeur: f64?`, `hauteur: f64?`, `texte`, `corps: f64?`,
  `couleur: texte?`, `fond: texte?`, `curseur: compte?`, `opérateur: u8?` (0 et, 1 ou, 2 mais, 3 parce que),
  `fichier d'origine: texte?`, `membrane: texte?`, `[poids]`, `miroir de: texte?`, `date?`
* **2, une flèche** : `id: texte`, `x`, `y`, `x2`, `y2` (quatre `f64`), `texte?`, `corps: f64?`, `couleur: texte?`,
  `forme: texte?`, `double: oui/non`, `relation: u8?` (0 est précurseur, 1 contredit, 2 hérite de, 3 inspire, 4 dépend de,
  5 illustre), `épaisseur: f64?`, `points de passage: [ x: f64, y: f64 ]`, `origine: texte?`, `cible: texte?` (les `id`
  des deux nœuds), `bloc d'origine: texte?`, `bloc cible: texte?`, `passage d'origine?`, `passage cible?`,
  `texte long: texte?`, `tableau de la cible: texte?`, `membrane: texte?`, `[poids]`, `miroir de: texte?`, `date?`
* **3, une membrane** : `id: texte`, `x`, `y`, `largeur`, `hauteur` (quatre `f64`), `couleur: texte?`, `titre: texte?`,
  `état: u8` (0 ouverte, 1 minimisée, 2 étirée), `[rideau]`, `membrane: texte?`, `[poids]`, `miroir de: texte?`, `date?`

**passage** : un `u8` ; 0 : `texte` ; 1 : `[ début: i64, fin: i64, citation: texte, avant: texte?, après: texte? ]`. Début et
fin comptent des octets du texte ; s'ils ne tombent pas sur la citation, c'est elle qu'il faut chercher.

**réserve** (ce qu'une autre version, ou un autre programme, a écrit dans ce nœud) : sa longueur en octets (`compte`), puis, si
elle n'est pas nulle, `[ nom: texte, tient à: u8, valeur ]`, la `valeur` étant un `compte` et autant d'octets. Les noms se
suivent dans l'ordre de leurs octets, chacun une fois ; autrement, c'est une erreur. Sa longueur couvre le compte et les champs,
exactement. Seuls les textes, les post-it, les flèches, les membranes et les images ont une réserve.

**Un champ de réserve nouveau, même connu de Glucose, ne fait monter ni le schéma du nœud ni celui du conteneur** : une réserve non
vide exige 17, une vide n'exige rien.

* **Gardez ce que vous ne connaissez pas**, tel quel, là où il est.
* **Changez le nœud, et retirez ce qui n'est plus vrai.** `tient à` dit de quoi un champ dépend. 0 : de rien, il reste toujours.
  1 : de ce que le nœud dit ; il part si son texte, sa couleur, ses domaines, ses bouts, son image changent, pas s'il bouge.
  Toute autre valeur : de tout ; il part au moindre changement, et une copie du nœud ne l'emporte pas. Écrivez 2.
* Ne comptent pas comme un changement : la hauteur d'un texte, le bout d'une flèche accroché à un nœud, les rideaux d'une membrane.
* **Pour y écrire un champ à vous**, mettez devant son nom une adresse qui vous appartient, puis une barre :
  `exemple.org/traduction`. Un nom sans barre est à Glucose, et Glucose seul en écrit ; les siens sont écrits plus bas, dès qu'ils
  naissent. Un champ qui nomme un autre nœud tient à tout. N'y mettez rien que vous ne diriez pas à tous ceux d'un document
  partagé : il part chez eux.
* **Un nom ne change jamais de sens** : un sens nouveau, même chez vous, prend un nom nouveau, et un nom retiré ne ressert jamais.
* **Un nom s'écrit** en minuscules sans accent, chiffres, tirets, points et barres, 128 octets au plus, sans morceau vide entre deux
  barres. Qui lit garde quand même les noms écrits autrement.
* **La valeur** est de préférence un mot lisible, en UTF-8 : un sens nouveau y prend un mot nouveau, et qui ne connaît pas un mot le
  garde. Une valeur qui n'est pas un mot commence par un octet, sa version ; si vous ne la connaissez pas, gardez le champ sans le lire.
* **Pour qu'un champ survive chez qui ne le connaît pas, demandez-vous qui le pleurerait.** Une version qui ne le connaît pas ne sait
  que le garder ou le retirer.
  * Il se recalcule (une capture, une mesure) : 1 ou 2, selon ce qu'il décrit. Il partira souvent, et vous le referez.
  * Quelqu'un l'a écrit, ou choisi : **0, toujours**, même s'il parle du texte. Mettez alors *dedans* de quoi savoir s'il est encore
    vrai, une empreinte des mots qu'il commentait par exemple. Il survit à tout, et c'est vous qui jugez en le relisant.
  * Une valeur dont une part est écrite et l'autre calculée fait deux champs : ensemble, la seconde emporterait la première.

**Les champs que Glucose écrit** dans la réserve d'un texte. Ils tiennent à 0, et leur valeur est un mot en UTF-8, sans longueur
devant : celle du champ suffit.

* `contour` : `rond` (coins ronds, sans trait), `carre` (coins vifs, un trait plein), `pointille` (coins ronds, un trait en tirets), `nu` (ni papier, ni trait, ni
  halo : les mots seuls). Absent : personne n'a choisi, dessinez-le comme vos autres textes. **Un mot que vous ne connaissez pas
  se dessine rond, et se garde.**
* `halo` : `0`, éteint. Absent, ou toute autre valeur : allumé.

Ce sont deux champs pour que deux personnes puissent changer l'un et l'autre en même temps. Revenir à l'ordinaire les retire : un
document où personne n'a rien choisi reste lisible par les versions d'avant 17.

**poids** (un domaine posé sur un nœud) : `domaine: texte`, `poids: f64`, de 0 à 1

**date** (la place d'un nœud dans le temps, telle que l'utilisateur la donne) : `début: i64`, `fin: i64`, `nom: texte?`. Ce sont des
**années**, négatives avant notre ère

**rideau** : `id: texte`, `propriétaire: texte`, `son nom: texte`, `sa couleur: texte`, `visible: u8` (0 de lui seul, 1 de
tous), `modifiable: u8` (0 par lui, 1 par tous), `replié: f64?`, `déplié: f64?`, `tableau: texte?`,
`[ id: texte, texte, créé: i64 ]`, `créé: i64`

**dossier** : `id: texte`, `nom: texte`, `couleur: texte`, `x`, `y`, `largeur`, `hauteur` (quatre `f64`),
`tableau qu'il ouvre: texte`, `miroir de: texte?`, `miroir du disque?`

**miroir du disque** : `dossier: texte`, `mode: texte`, `lu le: i64`, `filtre: texte?`, `sous-dossiers: oui/non`,
`ordre: u8?` (0 nom, 1 nom à l'envers, 2 type, 3 les plus gros d'abord, 4 les plus petits, 5 les plus récents, 6 les plus
anciens), `à relire: oui/non`

**panneau** (une case de storyboard) : `id: texte`, `rang: i32`, `description: texte`, `x`, `y`, `largeur`, `hauteur` (quatre
`f64`), dès 4 (`durée en ms: compte?`, `plan: u8?`, `textes: [texte]`), dès 5 (`storyboard: texte`)

**storyboard** : `format: u8`, `largeur: f64`, `colonnes: compte`, `écart: f64`, dès 4 (`durée d'une case en ms: compte`,
`champs: [texte]`), dès 5 (`id: texte`), dès 10 (`papier: u8`), dès 11 (`place du numéro: u8`, `numérotation: u8`), dès 12 (un
`oui/non` par champ : écrit sous les cases ; sans compte devant)

* `format` : 0 cinéma (16/9), 1 classique (4/3), 2 scope (2,35), 3 carré, 4 vertical (9/16)
* `plan` : 0 général, 1 ensemble, 2 moyen, 3 américain, 4 rapproché taille, 5 rapproché poitrine, 6 gros, 7 très gros
* `papier` : 0 clair, 1 sombre · `place du numéro` : 0 dans la bande, 1 dans le coin · `numérotation` : 0 pour « 1, 2, 3 »,
  1 pour « 2.1, 2.2 »
* avant le schéma 4, une case dure 2 000 ms et les champs sont « Dialogue », « Action », « Notes » ; avant le schéma 5,
  l'identifiant est `storyboard`
* **un panneau nomme son storyboard**. En lisant un **tableau** entier (la base, un instantané, une case de tableau),
  Glucose range un panneau dont le storyboard n'existe pas dans `storyboard`, qu'il crée au besoin, et retire un storyboard
  sans aucun panneau

**zone** : `case: texte`, `x`, `y`, `largeur`, `hauteur` (quatre `f64`)

**preset** : `id: texte`, `nom: texte`, `description: texte`,
`[ id: texte, nom: texte, couleur: texte, description: texte, rang: i32 ]`, `fourni: oui/non`, `créé: i64`

**domaine** : `id: texte`, `nom: texte`, `couleur: texte`, `icône: texte`, `défini le: i64`

## Ce que ces champs montrent

De quoi redonner au document son allure, et pas seulement ses mots.

**Qui est devant** : du fond vers l'avant, les membranes (la plus grande d'abord), les dossiers, les images, les textes, puis les post-its et les
flèches ensemble. Entre deux nœuds de même rang, le dernier de la liste est devant.

**Un texte**
* Son Markdown est le nôtre, court : titres `#`, petit texte `-# `, citations `> `, listes à puces et numérotées, tableaux `|`, trait, code entre
  ` ``` `, formules `$…$` et `$$…$$` (LaTeX), **gras**, *italique*, ~~barré~~, `code`, `[liens](adresse)`. Le reste n'est pas
  reconnu : ni HTML, ni image dans le texte, ni case à cocher.
* **Un retour à la ligne est une ligne neuve**, et non une espace.
* Sans largeur, 240 unités ; sans hauteur, 48 ; un post-it, 160 sur 120. La hauteur d'un texte n'est qu'un souvenir : Glucose la remesure, et
  un lecteur le peut aussi.
* Les lettres font 14 unités. `corps` et `curseur` sont écrits, plus personne ne les lit.
* Le `fichier d'origine` est un chemin sur le disque de son auteur.

**Une image**
* Ses octets se trouvent par `source`, la clé. `référence` dit seulement d'où elle vient ; l'adresse web, la page qu'elle montre. Ne suivez ni l'une ni
  l'autre sans qu'on vous le demande. Son format se lit dans ses premiers octets.
* **L'orientation que porte la photo (EXIF) s'applique d'abord**, puis le recadrage, puis le retournement de gauche à droite, puis la rotation, autour du
  centre, dans le sens des aiguilles.
* `largeur` et `hauteur` sont celles de ce qu'on voit, une fois recadré. La gauche et la droite d'un recadrage sont celles de l'original, même
  retourné. Les dimensions d'origine sont celles du fichier, en pixels, la photo debout.
* `ajustement` n'a aucune valeur connue : ignorez-le. `case` vient de la première version de Glucose et ne se montre pas.

**Une flèche**
* **Le nœud fait foi, pas le point.** Un bout qui nomme un nœud de ce tableau s'arrête à son bord, du côté d'où vient la flèche ; ou à la hauteur du
  passage, s'il en désigne un. `x`, `y` (ou `x2`, `y2`) ne servent que sans nœud, ou si le nœud n'existe plus.
* `forme` vaut `curved` pour une courbe ; tout autre mot, ou rien, est une ligne droite, d'un point de passage au suivant.
* `texte` est écrit sur elle ; `texte long` ne l'est pas. `bloc d'origine`, `bloc cible` et `tableau de la cible` ne se montrent nulle part.
* **Une citation qui revient plusieurs fois** : celle dont le voisinage ressemble le plus à `avant` et `après` ; à égalité, la plus proche de `début`. Un
  passage de sorte 0 est une suite de citations séparées par « ‖ ».

**Un rideau** est un canevas de plus dans une membrane : `tableau` le nomme. `replié` et `déplié` sont des parts de l'écran (0,1 et 0,9 sans eux) ; la liste
est faite de notes. Un rideau « de lui seul » est privé : ne le montrez pas sans le dire.

**`miroir de`** : d'un nœud, il dit de qui il est la copie, et rien ne les tient ensemble : ce que porte le nœud est vrai. D'un dossier, il ouvre le même
tableau que son modèle.

**Un nom qui ne mène nulle part** (une membrane, un modèle, un domaine, le bout d'une flèche) n'est pas une erreur : gardez-le, et faites comme s'il
était absent.

**`changé`** ne bouge plus depuis que l'histoire existe, et vaut souvent 0 : l'heure du dernier geste dit quand le document a changé.

## Lire sans se tromper

* Un octet de trop ou de moins dans un document, un geste ou un manifeste dit une erreur de lecture : le contenu doit
  tomber juste.
* Un champ que le schéma n'a pas encore vaut ce qu'il était avant d'exister : non, rien, ou 255 pour une opacité. Un même
  document peut donc mêler des gestes de schémas différents.
* Glucose ramène ce qui sort de son monde (± 8 388 608) : un nombre plus grand vient d'un fichier abîmé. Une taille négative est la
  même boîte, dite depuis son autre coin. Un domaine dont le poids sort de 0 à 1 est retiré.
* Une image se montre toujours un peu : son opacité ne descend pas sous 31, et son recadrage en laisse au moins un centième.
* Un nœud est dans la membrane que nomme son champ `membrane`, pas dans celle qui l'entoure à l'écran.
* Une image « gardée à côté » n'est pas dans le fichier : sa `source` est un chemin sur le disque de son auteur.

* **Dites ce qui manque.** Une queue qui ne se vérifie pas jusqu'au bout donne un document juste, mais plus ancien :
  `lire_glucose.py` l'écrit, le dit sur la sortie d'erreur, et rend 3. Une coupure exactement entre deux entrées ne se voit pas.

## Ce qui n'est pas dans ce fichier

Le texte en cours de frappe, les réglages, les codes d'un document partagé et les accès donnés aux IA vivent dans le
dossier de Glucose. Le fichier porte en revanche **son histoire** : un texte effacé s'y trouve encore. Pour donner
un document sans son passé, exportez-le.

## Ce qui changera d'ici la 2.0

**Le format n'est pas gelé.** Jusqu'à la 2.0, un schéma nouveau peut arriver avec une version ; cette page le suivra.

* Ce qui est écrit reste lisible : une version nouvelle ouvre tous les schémas d'avant, depuis le 1.
* Un numéro donné (une nature, une édition, une relation) ne change jamais de sens.
* Un champ nouveau s'ajoute avec un numéro de schéma de plus, et un document ne prend ce numéro que s'il s'en sert. Un champ de la
  réserve n'en demande aucun : elle est faite pour cela.
* Une sorte nouvelle de jalon, de lien ou de vue prendra une **nature nouvelle, de 0x80 ou plus** : toute version la saute, ouvre le
  document, et la recopie telle quelle quand elle récrit le fichier. Les natures 4, 5 et 6 ne prennent plus rien de nouveau.
* À la 2.0, un genre inconnu dans une de ces trois entrées (un autre logiciel a pu l'écrire) se gardera de la même façon, au lieu de
  faire refuser le fichier.
* **À la 2.0, le format sera gelé** ([pour une institution](INSTITUTION.md#ce-que-nous-ne-garantissons-pas)), et cette
  page avec lui.
