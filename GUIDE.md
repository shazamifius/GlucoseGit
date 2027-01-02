# Guide d'utilisation de Glucose

> Ce guide décrit **Glucose Rust tel qu'il est aujourd'hui**, geste par geste, d'après
> son code. Une ligne est fausse ? [Dites-le-nous](https://github.com/shazamifius/GlucoseGit/issues). Ce qui n'existe
> pas encore est dit à la fin.
>
> Vous cherchez l'ancienne version, **Glucose Tauri** ? Elle se télécharge dans l'onglet
> *Releases* ; ce guide ne la décrit pas.

**Sommaire** : [Premier lancement](#1-premier-lancement) ·
[Se déplacer](#2-se-déplacer) · [Poser](#3-poser) ·
[Sélectionner et manipuler](#4-sélectionner-et-manipuler) · [Les images](#5-les-images) ·
[Écrire](#6-écrire) · [Relier](#7-relier) · [Organiser](#8-organiser) ·
[Enregistrer et exporter](#9-enregistrer-et-exporter) · [Pas encore là](#10-pas-encore-là) ·
[Aide-mémoire](#aide-mémoire)

---

## 1. Premier lancement

Glucose s'ouvre sur une feuille noire, infinie, quadrillée de points. Au tout premier lancement,
un texte d'accueil est posé au centre ; ensuite, Glucose rouvre **le dernier document** sur lequel
vous travailliez, là où vous l'aviez laissé — même après un plantage.

En haut, la **barre d'outils** ; juste en dessous, les **onglets** des tableaux. En bas à
droite, la **minicarte**.

**Vous avez allumé l'interface neuve** ? Ce guide nomme les boutons de l'interface d'origine, et chacun se retrouve :
*Chercher*, en bas, puis le mot écrit sur le bouton (« Storyboard », « Trier », « Exporter »…). *Réglages* est sous le nom du document ;
*Collaborer*, sous *Partager*, puis *Tous les réglages*.

**Où sont les *Réglages*** ? Partout où ce guide écrit « *Réglages → …* », commencez par là :

- **sur un ordinateur**, le mot **GLUCOSE**, en haut à gauche ;
- **au téléphone**, la flèche au bord gauche de l'écran, puis *Réglages*, la dernière case ;
- **dans l'interface neuve**, le nom du document, en haut, puis *Réglages*.

Une règle vaut pour tout le logiciel : **ce qui modifie le document s'annule par `Ctrl+Z`**,
un geste entier à la fois (un glisser, une saisie, un lot d'images déposées).

### Travailler à deux

| | L'interface d'origine | L'interface neuve |
|---|---|---|
| **Vous** | *Collaborer*, *Partager ce document*, puis *Copier le code pour y travailler* | *Partager*, *Écrire à plusieurs*, puis *Créer le code et le copier* |
| **L'autre** | *Collaborer*, *Rejoindre…*, et y colle le code | *Partager*, *J'ai reçu un code*, et l'y colle |

Envoyez le code, pas le fichier : vous travaillez alors dans le même document, chacun dans son Glucose. **Un code est une clé** : qui l'a
peut entrer. Gardez pour vous *Copier le code de tes autres appareils* : il peut tout, même arrêter le partage. Pour montrer sans laisser écrire, donnez le code pour regarder.

### Vos documents

- **En ouvrir un autre** : `Ctrl+O`. Au téléphone, un appui long dans le vide, puis *Ouvrir un document…*. Dans l'interface neuve, le
  nom du document, en haut, puis *Mes documents*.
- **En commencer un** : `Ctrl+N`, ou *Nouveau document* aux mêmes endroits. L'ancien reste où il est ; sans nom, il se range parmi tes documents.
- **En jeter un** : *Jeter ce document*, tout en bas du menu du clic droit dans le vide (deux touchers au téléphone) ; dans l'interface
  neuve, sous le nom du document. Il va à la corbeille, et se reprend.

### Donner un accès à une IA

1. *Collaborer*, *IA…*, puis *L'accès d'une IA…*. Dans l'interface neuve : *Partager*, puis *Une IA*. La première fois,
   *Ouvrir l'accès*.
2. *Copier l'adresse*, et donnez-la à votre IA, et à elle seule. Chez Claude.ai : Personnaliser, Connecteurs, Ajouter un connecteur
   personnalisé.
3. La page de l'IA montre un code : tapez-le dans Glucose, puis choisissez *Où elle écrit*, *Ce qu'elle lit* et *Jusqu'à quand*.

Elle ne voit que ce que vous avez choisi. Le détail : [Donner un accès à une IA d'internet](#donner-un-accès-à-une-ia-dinternet).

---

## 2. Se déplacer

| Pour… | Faites… |
|---|---|
| **Zoomer** | la molette de la souris : le point sous le curseur reste sous le curseur. Au clavier : `Ctrl+=` zoome, `Ctrl+)` dézoome (`Ctrl++` et `Ctrl+-` sur un clavier anglais ou le pavé), `Ctrl+0` remet à 100 % |
| **Se déplacer** | glisser avec le bouton du milieu, ou avec le bouton droit |
| **Au pavé tactile** | glisser à deux doigts pour se déplacer, pincer pour zoomer |
| **Au téléphone** | un doigt qui glisse déplace la vue, même posé sur un bloc ; deux doigts zooment. Pour déplacer un bloc, touchez-le d'abord : choisi, il suit le doigt. Une membrane se tire par son nom ou par son bord |
| **Passer en mode main** | `Espace` ou `H`. On y **reste** : `V` ou `Échap` pour en sortir |
| **Voir ce qu'on a choisi, ou tout** | `F` : la vue vole jusqu'à cadrer la sélection — ou tout, si rien n'est choisi ; `Alt+F` : tout ce qui est posé |
| **Poser un signet** | `Ctrl+1` à `Ctrl+9` : la vue actuelle est retenue dans ce signet |
| **Revenir à un signet** | `1` à `9` : la vue y vole, à la bonne échelle |
| **Retrouver un mot** | `Ctrl+F`, ou « Chercher… » au clic droit dans le vide : dans tous les tableaux du document, sans se soucier des majuscules ni des accents ; `F3` et `Maj+F3` : le résultat suivant, le précédent. Dessous, « À peu près » : ce qui sonne pareil, ou s'écrit à une lettre près, dans votre recherche ou dans la note. Cherchez « pharmacie », vous trouverez aussi « farmacie » ; « rendezvous », « rendez-vous ». Un mot de moins de quatre lettres ne se cherche que tel quel. À égalité, ce qu'une personne a écrit passe avant ce qu'une IA a écrit. Dans l'interface neuve, chaque trouvaille dit qui l'a écrite ; si c'est vous, sur un autre appareil, tenez-la du doigt, ou clic droit, et répondez « C'est moi » : ce nom se lira « Toi », sur cet appareil seulement. **« Allumer les 25 »**, tout en bas de la liste (ou `Maj+Entrée`), éclaire d'un coup tout ce qui porte le mot et fait pâlir le reste ; des ronds au bord de l'écran disent combien il y en a plus loin, et de quel côté. `Échap` éteint ; au téléphone, touchez la phrase du haut, ou faites le geste retour |
| **Revenir d'où la vue est partie** | `Alt+Z` ; `Alt+Maj+Z` repart dans l'autre sens |
| **Voyager par la minicarte** | cliquer dedans, ou **maintenir et glisser** : la vue suit en douceur |
| **Régler la minicarte** | *Réglages → Minicarte…* : sa taille, et quand elle se montre : toujours, quand tout ne se voit pas, quand la vue bouge, ou jamais. Au téléphone, elle ne paraît d'abord que quand la vue bouge ; dans l'interface neuve, seulement si quelque chose est hors de l'écran |
| **Des textes sans papier** | *Réglages → Essais…*, ou « Texte nu » dans la palette (`Ctrl+Maj+P`) : il ne reste que les mots, sans lueur derrière eux. Une couleur choisie colore les mots eux-mêmes, éclaircie s'il le faut pour rester lisible ; un lien et du code gardent la leur. Le papier revient le temps d'écrire, et reste sous un texte posé sur une photo. Le même geste le remet partout |
| **Changer le contour d'un texte** | choisissez-le : après les couleurs, « Contour » montre quatre formes (dans l'interface neuve, sous « Couleur » au téléphone, au bout des couleurs ailleurs). **Rond**, je dis ; **carré**, c'est un fait ; **pointillé**, je glisse une idée ; **nu**, rien autour des mots. Un contour choisi l'emporte sur le réglage « Texte nu » ; touchez-le encore pour ne plus rien choisir. À côté, « Halo » éteint ou rallume la lueur. Plusieurs textes choisis changent ensemble, et `Ctrl+Z` défait. Sans halo, la couleur choisie passe au trait ; nu, elle passe aux mots. Au clavier : « Contour » ou « Halo » dans la palette (`Ctrl+Maj+P`). **Les appareils restés avant la version 55 n'ouvrent plus un document où un contour est choisi, ou un halo éteint** ; dans un document partagé, Glucose vous le dit avant de poser le premier |
| **Essayer d'autres lumières** | *Réglages → Essais…* : une fenêtre éclairée derrière le texte choisi, sa couleur franche autour de lui, une lampe qui éclaire ses voisins, la trace de ce qu'on a effacé, un papier clair, une couleur par sujet, et, en reculant, une lumière chaude pour ce que quelqu'un a écrit, froide pour une IA. Chacun s'allume et s'éteint seul, sur cet appareil seulement : ni le document, ni les autres n'en savent rien. *Grain de la lumière…* en choisit la sorte et la force ; *Couleur de la fenêtre…*, un prisme, une seule couleur, celle du texte ou de son sujet, ou presque du blanc. *Tout éteindre* remet tout comme avant |
| **L'interface neuve** *(à l'essai)* | *Réglages → Essais…*, ou « Interface neuve » dans la palette (`Ctrl+Maj+P`) : la barre s'en va, il reste six mots en bas, le nom du document et *Partager* en haut ; au téléphone, le tableau qu'on regarde se lit sous le nom, s'il y en a plusieurs. Le nom ouvre ce document, ses tableaux, les autres, la Time Machine et les réglages. Ce que portait l'ancienne barre se trouve par *Chercher*, en tapant son nom. Un outil se repose en le touchant une seconde fois ; ce qu'on a choisi a ses gestes et ses couleurs juste au-dessus des six mots, ou à leur place au téléphone ; *Supprimer* ne change jamais de place, au-dessus d'*Annuler* ; au téléphone, *Copier*, *Rétablir* et *Plusieurs* ont aussi la leur, sur la même rangée, et s'en vont quand ils ne servent pas. *L'ancienne interface*, au bas du menu du nom, la rend sans relancer |
| **Des taches ou des blocs de couleur à l'écran** | *Réglages → Dessiner par OpenGL* essaie un autre chemin vers la même carte graphique, tout de suite (sous Windows, à la prochaine ouverture). C'est mieux : *Garder OpenGL*. L'écran est vide : fermez Glucose et rouvrez-le, il dessine de nouveau comme avant. Le bouton n'est là que si l'appareil a les deux |
| **Changer de tableau** | cliquer un onglet ; `+` crée un nouveau tableau |
| **Gérer les onglets** | double-clic pour renommer ; glisser pour ranger ; la croix supprime (`Ctrl+Z` le rend) ; clic droit : renommer, supprimer, nouveau tableau, **importer un document** dans un onglet neuf. Un fichier `.glucose` lâché sur la barre d'onglets s'y ajoute aussi |
| **Importer un canevas d'Obsidian** | `Ctrl+O`, ou clic droit sur les onglets › importer un document, et choisir un `.canvas` : il entre dans un tableau neuf. S'il nomme des fichiers, Glucose demande le dossier où les lire, et n'ouvre rien ailleurs. Un bloc qui montre une section d'une note ne prend que cette section. Une flèche garde ses deux bouts ; Glucose choisit de quel côté elle s'attache. Ce qui n'a pas d'équivalent est compté et dit |
| **Importer un dessin d'Excalidraw** | par le même chemin, en choisissant un `.excalidraw`. Une boîte et son texte deviennent un post-it de sa couleur ; une zone ou un cadre, une membrane ; les flèches restent tenues à leurs deux bouts ; les images du fichier entrent avec leur cadrage. Ce qui est tracé à la main, ou une forme sans texte, devient une image. Rien d'autre que le fichier ne se lit |
| **Un domaine en double à l'import** | un document importé peut porter un domaine du même nom qu'un des tiens. Né du même domaine, il le rejoint ; né ailleurs, Glucose demande si c'est le même sujet, et rien n'entre avant ta réponse. « Non » te fait préciser le mot |

Les signets sont propres à chaque tableau et s'enregistrent avec le document. Les chiffres
se lisent sur la touche elle-même : sur un clavier AZERTY, pas besoin de `Maj`.

---

## 3. Poser

### Les outils

Choisissez un outil dans la barre ou par sa touche, puis cliquez sur la feuille. Après avoir
posé, Glucose revient tout seul à l'outil de sélection.

| Outil | Touche | Ce qui naît |
|---|---|---|
| **Sélection** | `V` | rien : c'est l'outil pour prendre et déplacer |
| **Main** | `H` ou `Espace` | rien : c'est l'outil pour se déplacer |
| **Texte** | `T` | un texte, prêt à écrire |
| **Post-it** | `N` | un post-it jaune, prêt à écrire |
| **Flèche** | `A` | une flèche : **un glisser la trace**, d'un texte à l'autre ou là où vous voulez ; Glucose dit ce qu'elle relie. **Ou touchez un texte, puis l'autre** : le premier brille en attendant, et toucher le vide y renonce |
| **Membrane** | `M` | un cadre en pointillés, nommé « Groupe » |
| **Dossier** | bouton de la barre | un dossier, qui contient un tableau à lui |

Avec un outil qui crée une boîte (texte, post-it, membrane, dossier), un **fantôme** suit le curseur et s'aimante à ses
voisins : le clic le pose exactement là. Un texte et un post-it naissent avec des mots provisoires
déjà sélectionnés : tapez pour le remplacer.

### Les images

| Pour… | Faites… |
|---|---|
| **Choisir des images sur le disque** | `Ctrl+I`, ou le bouton `Images` |
| **Ajouter des fichiers** | clic droit dans le vide (deux touchers au téléphone), **Ajouter des fichiers…** : textes, scripts, images, plusieurs à la fois |
| **Déposer depuis l'explorateur** | glissez un ou plusieurs fichiers sur la feuille |
| **Déposer depuis un navigateur** *(Windows, Linux)* | glissez l'image depuis la page : Glucose la **télécharge** lui-même. Une épingle Pinterest arrive dans sa pleine résolution d'origine |
| **Un tableau Pinterest entier** | collez son adresse, ou glissez-la depuis la barre du navigateur ; l'adresse courte de l'application, `pin.it/…`, marche aussi : ses épingles les plus récentes (Pinterest n'en publie qu'environ 25) arrivent rangées dans une membrane à son nom, chacune ouvrant sa page. Le tableau doit être public |
| **Coller** | `Ctrl+V` : une image copiée, une capture d'écran, ou du texte (qui devient un bloc) |
| **Une adresse web** | collez-la, ou partagez-la vers Glucose depuis le téléphone : l'aperçu de sa page se pose. Sous lui, une petite barre laisse choisir : **Aperçu**, **Photo**, **Toutes les photos**, **Lien**. Elle revient quand vous rechoisissez la page ; le dernier choix vaut pour la suivante |

**Quand Glucose va chercher une image ou une page**, le site voit votre adresse IP, comme si vous le visitiez. Glucose s'y
présente sous le nom d'un navigateur, Chrome sous Windows, suivi de « Glucose » : plusieurs sites ne donnent pas leurs
images à un programme qu'ils ne connaissent pas.

Formats lus : PNG, JPEG, WebP, GIF, BMP, et HEIC, celui des photos d'iPhone.

### Les autres fichiers

Déposer autre chose qu'une image marche aussi :

- un **fichier texte ou de code** devient un texte, son contenu mis en forme ;
- un **dossier** devient un dossier de Glucose qui montre ce qu'il contient — ses photos, ses textes, ses
  sous-dossiers —, relu à chaque entrée. Ses photos restent sur le disque : le document ne grossit pas.
  Pour les emporter avec lui, clic droit sur le dossier, ou dedans, dans le vide : **Garder ses photos dans
  le document** ;
- **tout autre fichier** devient une **tuile** à son nom. Un double-clic sur
  la tuile ouvre l'explorateur **sur** ce fichier, sans le lancer ;
- un **lien** glissé depuis la barre d'adresse *(Windows)* devient un texte qui porte
  l'adresse, cliquable ;
- **au téléphone** *(Android)*, **Partager → Glucose** depuis une autre application pose l'image, la vidéo,
  le lien ou le **texte** qu'elle donne : une phrase choisie dans une page garde l'adresse de sa page. Des
  **fichiers** aussi : partagés à plusieurs, ils se rangent dans une membrane « Fichiers reçus », et `Ctrl+Z`
  les retire tous. Un document **`.glucose`** rejoint vos documents, et Glucose
  propose de l'ouvrir. Tout autre fichier qui n'est ni un texte, ni une image, ni une vidéo ne se pose pas :
  Glucose dit son nom.

---

## 4. Sélectionner et manipuler

| Pour… | Faites… |
|---|---|
| **Sélectionner** | un clic |
| **Ajouter à la sélection** | `Maj` + clic ; `Maj` tenu puis glisser : un rectangle qui ajoute, même parti d'un bloc |
| **En choisir plusieurs, au téléphone** | dans l'interface neuve, touchez un bloc, puis *Plusieurs*, au-dessus d'*Entourer* : il s'allume, et chaque bloc touché s'ajoute, ou s'en va si vous le touchez encore. Un toucher dans le vide, ou sur *Plusieurs*, l'éteint et garde le choix. Dans les deux interfaces : tenez le doigt posé, dans le vide ou sur un bloc, puis glissez sans le lever : un rectangle choisit ce qu'il touche. Ou tenez un bloc, et touchez-en d'autres d'un autre doigt |
| **Retirer de la sélection** | `Ctrl` + clic ; `Ctrl` tenu puis glisser : un rectangle qui retire, même parti d'un bloc. Sur un lien, `Ctrl` + clic l'ouvre ; sur une flèche, il la suit ; déjà choisie, il la retire |
| **Sélectionner une zone** | glisser dans le vide : un rectangle se dessine |
| **Tout sélectionner** | `Ctrl+A` |
| **Voir à quoi un texte est relié** | le choisir : les textes que des flèches lui relient, de proche en proche, s'éclairent avec lui. Rien ne s'allume s'il est seul, ou si plusieurs éléments sont choisis |
| **Choisir tout ce qui est relié** | clic droit sur un bloc ou une flèche, ou la palette (`Ctrl+Maj+P`) : tout ce que les flèches relient, de proche en proche. Absent si rien n'est relié |
| **Atteindre l'élément du dessous** | recliquer au même endroit : chaque clic descend d'un cran dans la pile |
| **Déplacer** | glisser. L'aimant aligne sur les bords et les centres des voisins, avec des guides. **`Maj` pressé en route** : sur un seul axe, celui où la main va le plus. Sortir de la fenêtre — ou presser `Ctrl` en route — emporte les blocs vers un autre logiciel, sous Windows et sous Linux avec Wayland |
| **Déplacer au clavier** | les flèches `← ↑ → ↓` ; avec `Maj`, dix fois plus loin |
| **Aligner** | `Ctrl` + une flèche : chaque élément choisi vient sur le bord le plus avancé de la sélection, de ce côté ; une membrane emporte son contenu |
| **Distribuer** | `Ctrl+Maj+→` : côte à côte en ligne, dans l'ordre où ils se tiennent ; `Ctrl+Maj+↓` : en colonne. L'écart est celui du tiroir Trier |
| **Ranger** | le bouton de la barre, le clic droit, ou, dans la nouvelle interface, sous le nom du document : chaque discussion (des textes de deux mains reliés par des réponses) devient une colonne, ses flèches vers le bas ; le reste se resserre en gardant qui est à gauche et qui est au-dessus, et deux blocs côte à côte le restent ; plus rien ne se recouvre. Une membrane choisie, elle seule ; rien de choisi, tout le tableau. Ce qui est déjà rangé, un schéma, des notes seules et une photo verrouillée ne bougent pas ; un fil qui en tient une se range autour d'elle, et s'il ne peut pas, le message le dit. Aucun texte ne change, et `Ctrl+Z` rend tout. Ce qu'on regarde reste au même endroit de l'écran, le reste glisse autour. Le message porte un bouton « Revenir », jusqu'à ce qu'on écrive ou déplace quelque chose ; ensuite, « Défaire le rangement », au clic droit. Les deux marchent même si une IA a écrit entre-temps : ce que personne n'a déplacé depuis reprend sa place, le reste ne bouge pas |
| **Empiler en éventail** | `Ctrl+Maj+←` : les images choisies se posent les unes sur les autres, chacune un peu décalée ; on voit combien il y en a, et un clic attrape celle du dessous. `Ctrl+Maj+→` les remet côte à côte |
| **Arbre des membranes** | la palette (`Ctrl+Maj+P`, « Arbre des membranes ») ouvre une liste : les membranes et ce qu'elles contiennent, dans l'ordre de lecture ; un clic sur une ligne choisit le bloc et la vue le cadre |
| **Image suivante, précédente** | `Page bas`, `Page haut` : l'image d'après, ou d'avant, dans l'ordre d'ajout, devient la sélection et la vue la cadre ; au bout, on repart de l'autre bout |
| **Aller d'un bloc à l'autre** | `Tab`, `Maj+Tab` : le bloc suivant, ou le précédent, devient la sélection — de haut en bas, puis de gauche à droite, ce qu'une membrane contient juste après elle (l'ordre de l'Arbre des membranes). La vue ne bouge que s'il n'est pas à l'écran, ou s'il y est trop petit. Rien de sélectionné, on part de ce que l'écran montre. Touche tenue, on avance |
| **Ouvrir l'emplacement** | Palette (`Ctrl+Maj+P`) : « Ouvrir l'emplacement du document » ouvre le dossier du fichier, dans l'explorateur ; pas pour un brouillon |
| **Normaliser** | dans la palette : « Normaliser la hauteur », « la largeur », « la taille » (le plus grand côté), « l'aire », « l'échelle » (autant de pixels de l'original par unité) — les images choisies prennent la même mesure, leur moyenne ; chacune garde sa forme et son centre |
| **Redimensionner** | tirer l'une des huit poignées. Les coins d'une image gardent ses proportions, `Maj` les libère. `Ctrl` tenu, le côté d'en face suit en miroir : le bloc grandit depuis son centre (un groupe aussi). `Échap` pendant le geste rend la taille de départ |
| **Dupliquer** | `Ctrl+D` |
| **Grouper** | `Ctrl+G` : une membrane neuve entoure ce qui est choisi |
| **Dater** | `Maj+T` : une date, une période ou une ère. `Maj+R` ouvre la **frise chronologique**, en bas de l'écran : ce qui est daté hors de la fenêtre qu'on y règle s'estompe |
| **Supprimer** | `Suppr` ou `Retour arrière`. Plusieurs blocs d'un coup : un message dit combien, et *Annuler* est à côté |
| **Copier, couper** | `Ctrl+C`, `Ctrl+X` : la sélection part dans le presse-papiers, ses textes comme ses photos |
| **Passer devant, derrière** | `Ctrl+]` et `Ctrl+[`, ou le menu du clic droit |
| **Annuler, rétablir** | `Ctrl+Z` ; `Ctrl+Y` ou `Ctrl+Maj+Z`. Une sélection perdue revient au premier `Ctrl+Z` ; le suivant défait un geste. Au téléphone, deux doigts touchés, trois pour rétablir |
| **Revenir (téléphone)** | le geste retour d'Android referme ce qui est ouvert, le plus récent d'abord : un menu, un tiroir, une saisie, l'outil en main, un mot allumé. Dans un dossier, il remonte. Rien d'ouvert : il quitte Glucose |

**Le menu du clic droit.** Un clic droit *sans glisser* ouvre un menu sur place. Sur une
sélection : copier, couper, dupliquer, la cadrer, la dater, y répondre, montrer ses liens, la grouper
dans une membrane, la passer devant ou derrière, la supprimer ; sur une image, aussi la verrouiller,
retirer ses bordures, la retourner, la griser, la détourer. Dans le vide : *Coller* d'abord, si quelque
chose est copié ; puis écrire ici, relier deux blocs, entourer des blocs, tout sélectionner. Une entrée qui ne ferait rien ne se montre
pas. `Échap` ou un clic ailleurs le referme.

**La barre d'action.** Quand quelque chose est sélectionné, une barre apparaît en bas de
l'écran : le nombre d'éléments, puis ce qu'on en fait — écrire dedans ou y entrer, nommer une membrane, y répondre,
verrouiller, grouper dans une membrane, supprimer. « Supprimer » est toujours au bout. Pour un groupe, elle dit
aussi s'il tourne et grandit autour de son centre à lui, ou chaque élément autour du sien.

**L'aimant** se coupe et se rallume par le bouton `Aimant` de la barre d'outils, ou par la palette : chaque bouton de l'écran s'y trouve par son nom.

---

## 5. Les images

| Pour… | Faites… |
|---|---|
| **Faire tourner** | Glisser **juste à l'extérieur d'un coin** d'une image ou d'un groupe choisis (le curseur devient une flèche courbe), ou `Alt` + glisser un **coin**. Avec `Maj`, l'angle se cale par huitièmes de tour. Au menu : « Tourner de 90° » |
| **Recadrer** | Dans la barre d'action ou au menu, « Recadrer », puis tirez un côté, et « Fini » ; ou `Alt` + glisser un **côté**. L'image d'origine n'est pas touchée : le recadrage se défait à tout moment |
| **Retirer les bordures** | `Ctrl+B` : les bandes unies (noires, blanches…) autour des images sélectionnées disparaissent, sur tout le lot d'un coup |
| **Régler l'opacité** | `Ctrl+Alt+Maj` + glisser sur l'image : vers la gauche, elle s'efface ; vers la droite, elle revient. *Rendre opaque*, au clic droit, la remet. Au doigt : « Régler l'opacité » au menu, puis glisser sur la photo |
| **Retourner** | `Alt+Maj+H` de gauche à droite, `Alt+Maj+V` de haut en bas |
| **Niveaux de gris** | `Alt+G` ; encore, et les couleurs reviennent |
| **Pixels nets** | `Alt+P` : agrandie, l'image montre ses pixels au lieu de les lisser |
| **Détourer** | au clic droit : *Détourer : la forme principale*, ou *Retirer le fond uni* |
| **Remettre à l'origine** | `Ctrl+Maj+T` rend la taille et l'angle, `Ctrl+Maj+C` le cadre |
| **Verrouiller** | `L` : l'image ne bouge plus et se cerne de rouge. `L` à nouveau pour la libérer |

Le compte-rendu de `Ctrl+B` dit ce qu'il a fait : combien d'images recadrées, combien
n'avaient pas de bordure.

---

## 6. Écrire

### Ouvrir et fermer un texte

| Pour… | Faites… |
|---|---|
| **Écrire dans un texte ou un post-it** | double-clic : le mot visé est déjà sélectionné ; ou `Entrée`, une fois choisie |
| **Écrire de loin** | un texte trop petit pour se lire s'approche de lui-même dès qu'on y écrit ; fini, la vue revient exactement où elle était. Si vous la déplacez entre-temps, elle y reste. Le mot d'une flèche aussi |
| **Aller à la ligne** | `Entrée` |
| **Valider et sortir** | `Ctrl+Entrée` ou `Échap`, ou cliquer ailleurs ; le titre d'une membrane, aussi par `Entrée` (un texte, lui, va à la ligne) |
| **Annuler pendant la saisie** | `Ctrl+Z`, mot par mot ; au début de la saisie, il remonte au geste d'avant ; `Ctrl+Y` pour rétablir |

`Ctrl+S` enregistre même pendant qu'on écrit.

### Au clavier et à la souris

| Pour… | Faites… |
|---|---|
| **Sélectionner** | glisser ; double-clic sur un mot ; triple-clic sur un paragraphe |
| **Étendre la sélection** | `Maj` + clic, ou `Maj` avec n'importe quel déplacement |
| **Avancer par mot** | `Ctrl` + `←` `→` |
| **Monter, descendre** | `↑` `↓` : le curseur garde sa colonne |
| **Début et fin de ligne** | `Début`, `Fin` (la ligne visible) ; avec `Ctrl`, tout le texte |
| **Effacer par mot** | `Ctrl` + `Retour arrière` ou `Suppr` |
| **Copier, couper, coller** | `Ctrl+C`, `Ctrl+X`, `Ctrl+V` ; `Ctrl+A` sélectionne tout |

Les accents et les caractères composés passent par le clavier du système : tout ce que
votre disposition sait taper, Glucose le reçoit.

### La mise en forme

Les textes comprennent le Markdown. Au repos, les signes disparaissent ; pendant l'édition,
ils réapparaissent en gris.

| Écrivez… | Pour obtenir… |
|---|---|
| `# Titre` à `###### Titre` | des titres, du plus grand au plus petit |
| `- élément` ou `1. élément` | une liste à puces, une liste numérotée |
| `> citation` | une citation |
| ` ``` ` sur une ligne, puis le code, puis ` ``` ` | un bloc de code |
| `---` | un séparateur |
| `-# texte` | un petit texte |
| `**gras**`, `*italique*`, `~~barré~~`, `` `code` `` | la mise en forme dans la ligne |
| `[texte](https://…)` | un lien : `Ctrl` + clic l'ouvre dans le navigateur |
| des lignes comme `\| a \| b \|` | un tableau, colonnes alignées |
| `$…$` ou `$$…$$`, seuls sur leur ligne | une **formule LaTeX** centrée sur son paragraphe |
| `$…$` au milieu d’une phrase | la formule **dans la phrase** (`5 $ et 6 $` restent des prix) |

Les formules sont rendues par Glucose lui-même, sans navigateur : elles restent nettes à
n'importe quel zoom. Pour une formule **seule sur sa ligne** : pendant la saisie, ses
délimiteurs sont **verts** si elle est juste, **rouges** sinon, et un aperçu s'affiche à côté
du texte. Fausse, seule ou dans une phrase, elle montre sa source en rouge. Au double-clic, une formule dans une
phrase se sélectionne d'un bloc. Plus large que son bloc, elle rapetisse pour y
tenir ; élargir le bloc la regrandit.

Seuls les liens `http://`, `https://` et `mailto:` s'ouvrent, dans votre navigateur ou votre logiciel de
courriel. Toute autre adresse est refusée, et Glucose le dit : un document ne peut pas lancer un programme.

---

## 7. Relier

| Pour… | Faites… |
|---|---|
| **Tracer une flèche** | `A`, puis glisser d'un élément à un autre : les deux bouts s'y accrochent |
| **Continuer une idée** | un bloc choisi montre un « + » à ses côtés libres : tirez-le sur un bloc, il le relie, et le premier reste choisi pour en relier un autre ; tirez-le dans le vide, un texte relié y naît (tout près d'un bloc, il s'y relie) ; un simple clic le pose juste à côté. Entouré de près, il garde celui du côté le plus dégagé, par-dessus son voisin |
| **Écrire sur une flèche** | double-clic dessus |
| **Couder une flèche** | sélectionnez-la, puis tirez le losange au milieu d'un tronçon |
| **Retirer un coude** | double-clic sur le coude |
| **Dire ce que la flèche signifie** | sélectionnez une ou plusieurs flèches, puis une touche de `1` à `6` |
| **Retirer ce sens** | `0` |
| **Régler une flèche** | sélectionnez-la : une barre d'options apparaît. `Droite` ou `Courbe`, `Double sens`, l'épaisseur, et les six relations par leur sigle |
| **Faire partir une flèche d'une phrase** | dans la barre d'options, `Éditer le texte lié` : choisissez le passage exact dans le texte de départ, puis dans celui d'arrivée. Au survol de la flèche, ce passage s'éclaire |
| **Répondre à un bloc** | au clic droit, *Répondre* : un texte naît près de lui, déjà relié |
| **Voir ce qu'on vous a répondu** | « 2 réponses », sous la barre à gauche (dans l'interface neuve, à côté du nom du document) : un clic mène à la première, un autre à la suivante. Un point bleu marque ce que quelqu'un d'autre, ou une IA, a posé et que vous n'avez pas encore eu sous les yeux. Rien de cela ne sort de votre appareil |
| **Montrer ses liens** | `B`, sur un bloc choisi : tout ce qui lui est relié vient près de lui. Un clic sur l'un y mène, `Alt+Z` ramène, `Échap` referme |

Une flèche sans coude **contourne** d'elle-même ce qu'elle traverserait, par le plus court chemin.
Glisser un coin de ce détour le transforme en coude.

Les six relations :

| Touche | Relation |
|:-:|---|
| `1` | est précurseur de |
| `2` | contredit |
| `3` | hérite de |
| `4` | inspire |
| `5` | dépend de |
| `6` | illustre |

Quand aucune flèche n'est sélectionnée, les chiffres reprennent leur autre rôle : voler vers
un signet.

---

## 8. Organiser

### Membranes et dossiers

Une **membrane** regroupe ce qu'on y dépose : ce qui est posé dedans lui **appartient**, et la
déplacer emporte son contenu. La supprimer libère ce qu'elle contient, mais **emporte son rideau et tout ce qui y est écrit** ; `Ctrl+Z` rend tout. Double-clic
sur son titre pour la renommer.

**Le mode Focus** : double-cliquez dans le vide d'une membrane, ou clic droit et *Entrer dans la
membrane*, et il ne reste plus qu'elle et son contenu, sur un fond à sa couleur. `Échap`, ou dézoomer,
en sort. Zoomer n'y fait jamais entrer.

**Les rideaux** : dans le mode Focus, le `+` du bord droit crée un **rideau**, un espace à vous à côté de la
membrane, sans toucher à son contenu. Il reste visible sur le bord, à la largeur que vous tirez à la
souris (chacun la sienne, dans un document partagé) ; un clic passe de l'un à l'autre, `Échap` ramène à la membrane. Dans un document partagé, un rideau
**n'est que chez vous** : ni les autres, ni le serveur ne le reçoivent. Le globe, sous la flèche de retour,
décide de qui le voit : vous seul, ou tout le monde. Même ouvert, **vous seul y écrivez**, et seulement depuis
l'appareil où vous l'avez ouvert. Il ne s'ouvre que relié au partage. Le reprendre aussi : `Ctrl+Z` juste
après l'avoir ouvert, ou le globe. Le temps que le partage réponde, les autres le voient encore et vous ne pouvez pas
y écrire. Repris, il ne se rouvre que par le globe, jamais par `Ctrl+Z`.
Ouvert, il ne contient que des blocs : ni dossier, ni autre rideau. Sortez-les avant de l'ouvrir.
Ce que les autres en avaient reçu, ils ont pu le garder. Une copie du document, partagée ailleurs, n'emmène
aucun rideau ouvert : ni les vôtres, ni ceux d'un autre, et Glucose le dit.

Si quelqu'un retire la membrane sans savoir que vous venez d'y ouvrir un rideau, elle revient chez tous, avec lui.
Vous avez perdu l'appareil qui l'avait ouvert ? Depuis un autre, au même nom, supprimez la membrane : Glucose
demande, puis retire le rideau avec elle. L'appareil retrouvé garde chez lui, fermé, ce qu'il y avait écrit.

**Ce que rien n'empêche encore** : ce que Glucose envoie n'est pas signé. Quelqu'un à qui vous avez donné le code
« écrire », avec un Glucose modifié, peut se faire passer pour votre appareil et écrire dans votre rideau ouvert.
Un rideau que vous n'avez jamais ouvert n'a jamais été envoyé aux autres : personne ne peut le lire. Votre fichier
`.glucose`, lui, contient tous vos rideaux : qui reçoit le fichier peut les lire. Chez lui, ils se montrent
fermés, à votre nom suivi de « ta copie » : ce qu'il y écrit ne revient pas chez vous. Tant qu'un présent a un Glucose
trop ancien pour connaître cette règle, un rideau ne s'ouvre pas, et Glucose dit qui doit se mettre à jour.

**Arrêter de partager** se fait là où l'on partage : *Partager* dans l'interface neuve, *Collaborer* dans l'ancienne.
Plus personne n'entre, les codes ne mènent plus nulle part, et notre serveur efface ce qu'il gardait. Rien ne disparaît chez
les autres : chacun garde le document tel qu'il l'a. Pour qu'une seule personne sorte, touchez son nom dans *Partager*.

**Dans un document partagé, retirer n'est pas effacer.** Le serveur garde, chiffré, chaque geste envoyé : avec le
code, une personne qui rejoint plus tard peut techniquement relire ce qui a été écrit avant elle, même retiré
ou repris depuis. Pour que les prochains n'en aient rien, `Changer les codes`, dans Collaborer, repart du document tel
qu'il est aujourd'hui, dans un partage neuf. Mais n'y écrivez pas un secret en comptant l'enlever : qui l'a reçu l'a gardé.

Un **dossier** ouvre sur un autre tableau. Posé par-dessus des éléments, il les
**emporte** à l'intérieur. Double-clic pour y entrer : la vue plonge dedans. Le **fil
d'Ariane**, en haut, permet de remonter. Un clic pendant la plongée la termine aussitôt.

### Les panneaux

Les panneaux s'ouvrent depuis la barre d'outils et se rangent sur le côté. On les déplace par
leur poignée `⠿⠿` ; les tirer hors de l'écran les ferme.

| Panneau | Ce qu'il fait |
|---|---|
| **Trier** | range les images choisies (ou tout le tableau) d'un geste, annulable. Tris : ordre actuel, couleur, grand vers petit, petit vers grand, portrait, paysage, sombre vers clair, clair vers sombre, **nom** (celui du fichier, « photo 2 » avant « photo 10 » ; une image collée n'en a pas : à la fin), **ordre d'ajout** (la plus ancienne d'abord), **chemin** (un dossier après l'autre) et **hasard** (chaque « Appliquer » rebrasse). Dispositions : rangées compactes, colonnes façon Pinterest, grille alignée, même hauteur, par planche d'images. Le bloc rangé ne recouvre rien : s'il le ferait, il glisse à la place libre la plus proche, et des images d'une membrane y restent |
| **Timer** | un minuteur Pomodoro : 25, 15 ou 5 minutes |
| **Storyboard** | pose une grille de cases numérotées, au format choisi (16:9, 4:3, Scope, carré, vertical). Une image lâchée dans une case s'y cadre ; chaque case porte sa description et ses champs. On le **lit** comme un film, et on l'**exporte** en planches : un PDF, ou une image PNG par planche |
| **Time Machine** | `Ctrl+H`, ou son bouton. L'histoire du document, geste par geste : glissez sur la réglette ou cliquez un point pour **voir** le passé (l'écran se borde d'ambre, rien n'est modifié) ; un clic y choisit un bloc, `Ctrl+C` le copie, pour reprendre un texte effacé sans rien restaurer ; `Restaurer` y revient, et `Ctrl+Z` défait cette restauration. Un bloc choisi, l'onglet `CECI · 12` ne laisse sur la réglette que ses gestes à lui ; `←` et `→` vont de l'un à l'autre. `Restaurer seulement ceci` lui rend son contenu d'alors, à sa place d'aujourd'hui, sans toucher au reste ; effacé, il revient où il était, et en copie dans un document partagé. La ligne dessous le dit avant le clic, et prévient si un texte écrit dans un rideau personnel sera lu de tous. `Tout le document` rend la page entière. Les **jalons** portent leur date ; `+ Marquer un jalon` en nomme un. Le dernier `Ctrl+S` garde sa ligne ; ceux d'avant tiennent en une seule, qu'un clic déplie. `Échap` revient au présent |
| **Domaines** | crée des domaines (des thèmes), les renomme, change leur couleur et leur sigle, les supprime après confirmation. On les assigne à la sélection avec un poids, de 20 % à 100 %, et chaque élément affiche une jauge par domaine |

---

## 9. Enregistrer et exporter

**Glucose enregistre à chaque geste.** Un document qui a un nom s'écrit au fil de l'eau, sans
jamais figer l'écran ; un document sans nom vit dans un **brouillon**. **Fermer ne demande rien** : il se
range alors dans le dossier `Glucose` de ton dossier personnel, sur cet ordinateur, sous ses premiers mots (la date, s'il n'en a pas),
et se retrouve en tête de `Ctrl+O`. Une question ne vient que si le disque refuse et que partir perdrait
quelque chose. Un texte en cours de frappe survit même à un plantage.

| Pour… | Faites… |
|---|---|
| **Nommer, poser un jalon** | `Ctrl+S` : un dialogue la première fois ; ensuite, un **jalon** dans la Time Machine |
| **Enregistrer sous** | `Ctrl+Maj+S` : une copie du document **et** de son histoire |
| **Ouvrir** | `Ctrl+O`. Les documents de **Glucose Tauri** s'ouvrent aussi, sans être réécrits |
| **Jeter un document** | *Jeter ce document*, tout en bas du menu du clic droit dans le vide (deux touchers au téléphone) ; dans l'interface neuve, dans le menu du nom ; ou par *Chercher* ; ou le clic droit sur lui dans `Ctrl+O` (un appui long au téléphone), qui propose aussi de le renommer et de le dupliquer. Il va à la corbeille de l'ordinateur, et la liste offre de le reprendre ; au téléphone, il attend parmi les documents jetés, au bas de la liste. Un disque qui n'a pas de corbeille refuse : rien n'est effacé à la place |
| **Exporter le tableau** | `Ctrl+E`, ou le bouton `Exporter` : en image (`.png`), en Markdown (`.md`), en image vectorielle (`.svg`) ou en page web (`.html`), selon le nom choisi. **Ce qui est choisi part seul** ; rien de choisi, tout le tableau |

Le fichier `.glucose` range chaque image **une seule fois**, même posée cent fois, dans le fichier
lui-même. L'export en image et en SVG contient tout le tableau, ou
seulement ce qui est choisi, s'il y a un choix.

**La miniature dans l'explorateur de fichiers** (Linux, avec les paquets `.deb` et `.rpm` ; GNOME, KDE et XFCE) :
un `.glucose` montre le tableau que vous regardiez en dernier. Votre document est le seul fichier lu, et rien ne part
sur internet ; un document abîmé garde son icône.

**Les mises à jour** arrivent d'elles-mêmes : Glucose propose la nouvelle version au lancement, ou quand vous y revenez,
vérifie sa signature, et se relance. Au téléphone, Android ferme Glucose pour l'installer : rouvrez-le ensuite
vous-même.

### La fenêtre

**Le mode référence** (`Ctrl+Maj+A`, ou `Alt+T`, ou *Mode référence* au clic droit) garde votre
référence au-dessus de Blender, Krita ou Photoshop, et rien d'autre qu'elle : plus d'interface, plus
de cadre, la fenêtre **au premier plan**. Le clic droit glissé déplace la fenêtre, ses bords la
redimensionnent ; au pavé tactile, `Alt` + glisser la déplace et `Alt` + pincer l'agrandit. Le menu
du clic droit reste. Glucose retient le mode d'une session à l'autre ; le même geste le défait.

Le premier plan : sous Windows, macOS et X11, le système le permet. **Sous Wayland, aucune règle
commune ne le permet** : Glucose passe par l'outil de chaque bureau — **essayé sur niri** ; écrit pour
**KDE Plasma**, **Hyprland** et **sway** sans y avoir encore été essayé ; **GNOME** n'offre aucune voie à une application, et
Glucose vous le dit.

### Image floue ou aux couleurs poussées *(Windows, carte NVIDIA)*

L'application NVIDIA peut prendre Glucose pour un jeu et lui appliquer ses filtres. Dans l'application
NVIDIA : *Graphiques → Glucose* (ou *Paramètres du programme*), puis désactivez **RTX HDR**,
**RTX Dynamic Vibrance** et la **netteté d'image** (*Image Sharpening*). Nous cherchons un moyen de
l'éviter sans réglage de votre part : aucun n'est documenté par NVIDIA à ce jour.

### Donner un accès à une IA d'internet

Une IA qui travaille chez elle (Claude, Mistral…) ne peut pas joindre votre ordinateur directement. Ce qu'elle lit et écrit
dans Glucose passe donc par **notre serveur**, tenu par l'auteur. **Il voit passer ce contenu, et n'en garde
rien.** Rien n'y passe tant que vous n'ouvrez pas l'accès vous-même, et une IA n'y entre qu'après votre accord. Un document
partagé passe par le même serveur, mais chiffré : là, il ne peut pas lire.

**D'abord, un code de trois chiffres.** La page que votre IA ouvre dans le navigateur le montre ; vous l'écrivez dans Glucose. Vous
n'avez rien demandé, et aucune page ne montre de code ? Refusez : quelqu'un d'autre essaie d'entrer.

**Vous choisissez la membrane où elle travaille.** Quand elle demande à entrer, Glucose dit son adresse, puis vous demande :

- **Où elle écrit** : une membrane de ce document, ou une neuve qui naît avec votre accord. Elle n'écrit nulle part ailleurs.
- **Ce qu'elle lit** : cette membrane seule, et celles que vous cochez en plus. Du reste, elle ne voit rien, pas même que cela
  existe.
- **Jusqu'à quand** : pour cette fois, ou jusqu'à ce que vous le repreniez.

« Autoriser » reste éteint tant que vous n'avez pas choisi. « Tout le document… » existe encore, à part : l'IA y lit aussi vos
membranes personnelles.

**L'accès vaut pour ce document, et pour lui seul.** Il le suit si vous le renommez ou le déplacez, pas si vous le copiez. Vous en
ouvrez un autre et l'IA y revient ? Elle n'en lit rien, pas même le nom ; Glucose vous demande une fois si elle peut y entrer aussi,
et « Refuser » vaut jusqu'à ce que vous fermiez Glucose. Un document que vous n'avez pas encore enregistré ne s'ouvre à elle que
pour cette fois. « Tous mes documents » se choisit en toutes lettres : il vaut aussi pour ceux que vous ouvrirez plus tard.
*Collaborer → Les IA qui ont un accès* dit lesquels chacune peut lire, et vous laisse en reprendre un seul.

Sous la membrane, une plaque dit **qui y lit et y écrit**. Touchez-la pour voir ce que l'IA a posé, ou lui reprendre son accès.
Une IA que vous refusez ne redemande plus, tant que Glucose reste ouvert : *Collaborer → Les IA qui ont un accès* lui en rend le droit.

Une école, une entreprise, peut avoir le sien : le code est dans `outils/porte`, et la variable d'environnement
`GLUCOSE_RELAIS` donne son adresse, en `https://`. Une adresse qui ne convient pas laisse l'accès fermé ; Glucose ne
prend jamais un autre serveur à la place.

### Parler à l'IA du tiroir

*Collaborer → IA → Parler à Gemini, avec ta clé…* ouvre un tiroir où une IA de Google vous répond, lit votre document et y
écrit. Il y faut **votre clé** Google AI Studio. Google réserve ce service aux adultes et, en Europe, demande un compte payant.

**À chaque message partent chez Google** :

- **toute la conversation** de ce document ;
- **tout ce que l'IA y a lu du document** : vos textes, ceux de vos rideaux compris, même jamais ouverts aux autres, le nom de qui les a écrits, et un texte retiré si elle a relu
  l'histoire. L'image de vos photos ne part pas.

Rien de cela ne passe par notre serveur. **Chaque document a sa conversation** : dans un autre, rien du
premier ne part ; revenez, vous la retrouvez. « Nouvelle conversation » et fermer Glucose l'effacent ici, pas chez Google.

**« Arrêter » arrête à l'instant** : plus rien ne s'écrit. Ce que l'IA avait déjà fait s'annule.

**Avec une clé gratuite, Google peut se servir de ce qu'il reçoit, et des personnes peuvent le lire.** Dans l'Espace
économique européen, en Suisse et au Royaume-Uni, il applique aux clés gratuites les règles des clés payantes. Ce sont
[ses conditions](https://ai.google.dev/gemini-api/terms), lues le 30 décembre 2026 ; elles peuvent changer. N'y mettez rien
de confidentiel.

### Ce que disent vos photos, partagées ou exportées

Un appareil écrit dans une photo où elle a été prise, qui l'a prise, et son propre numéro de série. Glucose ne l'envoie pas :
dans un document partagé, dans un export SVG ou une page web, une photo part sans son lieu, son auteur, son propriétaire ni
ces numéros. Un copyright, lui, part avec, et
l'image ne change pas. **Votre document garde vos photos entières.** Pour tout envoyer : *Collaborer → Ce que disent tes
photos…*.

**Le nom du fichier reste chez vous** aussi : « anniversaire Léa Lyon.jpg » s'appelle « image.jpg » chez les autres. Il ne part que si
vous choisissez de tout envoyer. Une photo posée avec une version d'avant la beta.34 garde son nom dans le document, et le dit encore.

Ce qui part encore tel quel : les vidéos et les GIF. Les photos partagées avant que ce réglage existe ont été envoyées
telles quelles. Et un fichier `.glucose` que vous envoyez vous-même porte vos originaux, lieu et nom compris.

### Réseau fermé, ou machine gérée : couper la recherche de mises à jour

Au lancement, puis au plus une fois par heure quand vous y revenez, Glucose demande à GitHub s'il existe une version plus
récente. **C'est la seule demande qu'il fait sans vous avoir posé de question.** Un document partagé, ou l'accès des IA, que
vous avez laissés ouverts se relient aussi à l'ouverture, jusqu'à ce que vous les fermiez.

Pour qu'il ne demande rien à GitHub, définissez la variable d'environnement `GLUCOSE_SANS_MISE_A_JOUR=1` avant de le lancer. Les mises à jour ne s'installent alors
que si vous les posez vous-même. **Lancé par Nix, c'est pareil** : une version publiée pose la même question à
GitHub, obéit aux mêmes réglages, et vous dit quoi taper ; elle n'installe rien elle-même. Le code du jour, compilé
par Nix, ne demande rien.

Sans terminal : [ouvrez les *Réglages*](#1-premier-lancement) — la fenêtre **« Réglages »** dit l'état
de chaque réglage et ouvre sa fenêtre — ou, dans la palette (Ctrl+Maj+P), **« Version et mises à jour… »** : elle
dit la version de votre Glucose, et coupe ou rétablit cette recherche ; le choix est retenu d'un lancement à l'autre.

---

## 10. Pas encore là

Ces boutons existent déjà dans la barre d'origine, et **disent eux-mêmes** qu'ils ne font rien
encore. Aucun ne fait semblant.

| Bouton | Où il en est |
|---|---|
| **Planche d'images** | « Créer une planche d'images » est grisé : un preset sera l'interface entière (Glucose, PureRef, Figma, Miro), pas un gabarit de zones |
| **Plugins** | une seule forme pour l'instant : « Installer un plugin… » pose un preset publié sur GitHub, par son adresse ; aucune IA locale — une IA passe déjà par l'accès des IA (MCP) |
| **Trans-domaines** | une vue de tous les domaines ensemble, encore en recherche |

---

## Aide-mémoire

| Touche | Action | | Touche | Action |
|---|---|---|---|---|
| `V` | sélection | | `Ctrl+Z` | annuler |
| `H` / `Espace` | main | | `Ctrl+Y` | rétablir |
| `T` | texte | | `Ctrl+A` | tout sélectionner |
| `N` | post-it | | `Ctrl+C` / `X` / `V` | copier, couper, coller |
| `A` | flèche | | `Ctrl+D` | dupliquer |
| `M` | membrane | | `Suppr` | supprimer |
| `F` | voir la sélection (ou tout) | | `Ctrl+B` | retirer les bordures |
| `Alt+F` | voir tout | | `Ctrl+F` | chercher un mot, ou une fonction |
| `L` | verrouiller | | `Ctrl+]` / `[` | devant, derrière |
| `1`–`9` | aller au signet | | `Ctrl+1`–`9` | poser un signet |
| `1`–`6` | sens d'une flèche | | `0` | retirer ce sens |
| `← ↑ → ↓` | déplacer | | `Ctrl+I` | importer des images |
| `Échap` | sortir, annuler le geste | | `Ctrl+S` | nommer, poser un jalon |
| `Ctrl+Maj+A` | mode référence | | `Ctrl+Maj+S` | enregistrer sous |
| `Ctrl+H` | Time Machine | | `Ctrl+O` | ouvrir |
| `Ctrl+G` | grouper | | `Maj+T` / `Maj+R` | dater, frise chronologique |
| `Alt+Z` | la vue d'avant | | `B` | montrer ses liens |
| | | | `Ctrl+E` | exporter |

---

<div align="center">

[Retour au README](README.md)

</div>
