**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Quel fichier prendre ?** Windows : `setup.exe`. Mac : `mac.zip`. Android : `android.apk`. Linux : `AppImage` partout, ou `.deb` pour Debian et Ubuntu, `.rpm` pour Fedora. Les autres, dont les `.sig`, servent à Glucose lui-même : ne les téléchargez pas.

**Ce qui change depuis la 2.0.4-beta.59** — au téléphone, un doigt qui glisse ne déplace plus vos blocs ; on écrit de loin et l'on se voit écrire ; fermer ne demande plus rien ; et ce que vous tapez résiste mieux au geste d'un autre.

**Au doigt**
* **Glisser déplace la vue, jamais un bloc par accident.** Pour emporter un bloc, touchez-le d'abord, puis glissez.
* **« Plusieurs »**, dans la nouvelle interface : touchez un bloc, puis *Plusieurs*, et chaque bloc touché s'ajoute. Le vide y met fin, et garde le choix.
* **« Copier » et « Rétablir » ont leur place**, sur la même rangée. Pendant que vous écrivez, « Rétablir » ne parle que de ce que vous tapez.
* **Glucose dit maintenant à Android ce que ses images coûtent**, ce qui devrait l'aider à ne pas ralentir. Pas encore vérifié sur un vrai téléphone : dites-nous si c'est plus fluide chez vous.
* **Dans la nouvelle interface, un bouton agit quand le doigt se lève**, et un geste à deux doigts n'efface plus rien en passant.

**Écrire**
* **Écrire de loin, et se voir écrire** : sur un texte trop petit pour se lire, la vue s'approche ; fini, elle revient exactement où elle était. Si vous la bougez entre-temps, elle y reste.
* **« Restaurer » pendant qu'on écrit ne perd plus la phrase** en cours.
* **`Suppr` ôte le bloc choisi**, pas la case d'avant.
* **Nommer un groupe remplace « Groupe »** au lieu de s'écrire derrière.
* **Le mot de bienvenue laisse la place** à votre première idée.
* **Une flèche finit par une pointe**, plus par un petit rond, et le mot posé dessus a la taille d'un texte.
* **« Ranger » garde côte à côte ce qui l'était.**

**Vos documents**
* **Fermer ne demande plus rien.** Un travail que vous n'avez pas nommé se range sous ses premiers mots, dans un dossier `Glucose` **que vous verrez apparaître dans votre dossier personnel**. Une question ne reste que si partir perdrait quelque chose.
* **Un document partagé que vous fermez avant que tout soit parti le dit** dans la liste des documents.
* **Un très grand document s'ouvre avec moins de mémoire** : cent mille textes, environ 35 Mo de moins. Sur un document ordinaire, rien ne change.
* **« Budget v1.2 » garde son nom en entier** : ce qui suivait le point se perdait.
* **Rien qui jette n'est proposé d'avance** : Entrée ne jette plus un document que vous n'avez pas choisi. Et avant d'envoyer vos photos, le choix encadré est le plus discret.
* **« Garder l'ancienne »** remplace « Plus tard », quand Glucose propose sa nouvelle interface : il voulait dire jamais, et ne le disait pas.

**À plusieurs**
* **Ce que vous tapez survit au geste d'un autre, même si Glucose est tué juste après.** Il arrivait qu'à la réouverture, la phrase en cours soit effacée.
* **Quelqu'un range le bloc où vous écrivez : vous l'y suivez**, sans perdre le curseur, et Glucose dit où il est. Quelqu'un le supprime : votre texte continue dans un bloc neuf.
* **« Arrêter de partager » arrête du premier coup**, même si un autre écrit, et tout ce qui vous en était arrivé reste chez vous.
* **Un partage coupé pendant que son document partait se répare** : revenez, et les autres le reçoivent en entier.
* **Un bloc que vous tenez ne s'envole plus** quand un calcul se termine.

**Votre vie privée**
* **Notre page sur le journal technique disait faux, et elle est corrigée.** Elle promettait que personne d'autre que l'auteur de Glucose ne le lisait. Une IA (Claude, d'Anthropic) l'aide à le lire, et le faisait déjà. Si cela change votre réponse, *Journal technique…*, puis « Non », efface ce qui est parti.
* **Le premier « oui » n'envoie plus rien de la session d'avant.** Il disait encore comment elle avait fini, et son plantage s'il y en avait eu un.

**Android 5 à 10 : Glucose s'y ouvre de nouveau.** De la bêta 13 à la bêta 58, il ne s'ouvrait pas. Installez celle-ci par-dessus : vos documents y sont. Vérifié sur Android 10 ; pas encore sur les plus anciens.

**Sans carte graphique utilisable, l'écran ne s'ouvre plus noir** jusqu'au premier geste.

**Au téléphone, plus rien de vous ne reste dans le cache**, qu'Android vide quand il veut : il y dormait parfois un double de votre clé d'IA, et un réglage éteint pouvait revenir.

**Installer sur Mac, toujours à l'essai**

* **Un seul fichier, `Glucose_{version}_mac.zip`**, pour les puces Apple et les Mac Intel. Double-cliquez dessus, puis glissez Glucose dans le dossier Applications.
* **La première ouverture demande trois pas**, parce qu'Apple ne connaît pas Glucose : nous ne payons pas son inscription. Il n'y a rien trouvé de mauvais, et ne dit pas non plus qu'il est sûr.
  1. Ouvrez Glucose : macOS l'arrête. Fermez sa fenêtre, sans le mettre à la corbeille.
  2. Menu Apple › Réglages Système › Confidentialité et sécurité ; descendez jusqu'à « Sécurité », et cliquez « Ouvrir quand même ». Ce bouton reste environ une heure.
  3. Confirmez, avec le mot de passe de votre Mac.
* **Ensuite, un double-clic suffit**, et Glucose vous propose les versions suivantes : un oui, et il se met à jour lui-même. Ouvert depuis Téléchargements, il vous dit de l'y glisser.
* **Vous aviez déjà Glucose sur ce Mac ?** Cette version-là (la 1) ne vous proposera pas celle-ci : téléchargez-la ici, puis remplacez l'ancienne dans Applications.
* **Ce qui est essayé**, sur quatre Mac de GitHub (macOS 15 et 26, puces Apple et Intel) : ouvrir, écrire, rouvrir ; et sur trois d'entre eux, passer d'une version à la suivante ; celui à puce Intel sous macOS 26 y met parfois plusieurs minutes, ou n'y arrive pas (voir les défauts connus). **Ce qui ne l'est pas** : l'application glissée à la main dans Applications, et ces trois pas faits par une main, le pavé tactile, un macOS plus ancien. Si vous avez un Mac, [dites-nous ce que vous voyez](https://github.com/shazamifius/GlucoseGit/discussions).

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci, sauf ceux où vous avez choisi un contour ou éteint un halo : il leur faut la beta.55. Une version d'avant la beta.13 n'en ouvre aucun, et dans un document partagé, elle ne voit pas les textes neufs.

* **Vous venez de la beta.57 ou d'avant ?** La [2.0.4-beta.58](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.58) sait arrêter un partage, jeter un document et le reprendre, pèse moins, au téléphone surtout, et ne rouvre plus tout seul un document qui l'a fait tomber. Sa page disait « « Partager » dit qui voit le document », et c'était trop : il dit **qui est entré**, présents et absents pour celui qui partage, présents seulement pour un invité ; une IA y est dite sans son nom.
* **Vous venez de la beta.56 ou d'avant ?** La [2.0.4-beta.57](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.57) ne se fige plus quand on revient dans un document partagé, même après un mois d'absence, garde vos réglages au téléphone, et propose d'elle-même la nouvelle interface. **Elle ferme aussi quatre défauts de sécurité, alors mettez à jour** : sous Windows, Glucose pouvait charger une bibliothèque qui n'était pas celle du système ; un fichier copié par une autre application pouvait lui faire contacter un autre ordinateur sans vous le demander ; sous Linux, des fichiers de passage vivaient dans un dossier commun à tous les comptes ; et votre clé de Gemini pouvait partir ailleurs que chez Google. Sa page dit le reste.
* **Vous venez de la beta.55 ou d'avant ?** La [2.0.4-beta.56](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.56) apporte une interface plus calme et d'autres lumières, à allumer dans *Réglages → Essais…*, relie deux textes en deux touches, et retrouve un mot mal écrit. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.54 ou d'avant ?** Depuis la [2.0.4-beta.55](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.55), ce que vous écrivez au téléphone n'attend plus vos photos, deux personnes qui récrivent le même texte gardent leurs deux versions, et chaque document a sa conversation avec l'IA. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.53 ou d'avant ?** La [2.0.4-beta.54](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.54) ne se ferme plus quand on fait défiler un long texte qui contient un tableau ou un trait, suit un document déplacé pendant qu'on y écrit, finit d'écrire avant qu'Android ne ferme Glucose, et rend une mise à jour interrompue sans danger sous Windows. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.52 ou d'avant, sur un téléphone à puce PowerVR ?** La [2.0.4-beta.53](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.53) n'y dessine plus par Vulkan, par prudence : un de ces téléphones s'est figé en entier. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.49 ou de la beta.48 ?** En revenant dans un document partagé, les blocs posés par les autres pouvaient rester invisibles, sans être perdus : c'est réparé depuis la [2.0.4-beta.50](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.50), qui prépare aussi une très grande photo avec bien moins de mémoire. Mettez à jour tous les appareils du partage. Sa page dit tout ce qu'elle a changé.
* **D'une version plus ancienne ?** Mettez à jour tous vos appareils, téléphone compris, surtout ceux qui partagent un document : des défauts de sécurité et des textes perdus ont été réparés depuis. [Toutes les versions](https://github.com/shazamifius/GlucoseGit/releases), chacune avec ce qu'elle a changé.

{defauts}
