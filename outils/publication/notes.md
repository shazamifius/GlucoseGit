**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Quel fichier prendre ?** Windows : `setup.exe`. Mac : `mac.zip`. Android : `android.apk`. Linux : `AppImage` partout, ou `.deb` pour Debian et Ubuntu, `.rpm` pour Fedora. Les autres, dont les `.sig`, servent à Glucose lui-même : ne les téléchargez pas.

**Ce qui change depuis la 2.0.4-beta.55** — revenir dans un canevas partagé ne fige plus Glucose, même après un mois d'absence.

**Revenir dans un canevas partagé**

* **Vous continuez pendant que le travail des autres arrive.** L'image restait figée le temps de tout rejouer : plus de dix secondes sur un appareil lent, après un mois très chargé. Glucose dit maintenant combien de gestes arrivent, et les pose d'un coup quand vous vous arrêtez un instant.
* **Fermé, ou arrêté net, en plein retour, rien ne se perd** : il recommence à l'ouverture suivante.
* **`Ctrl+Z` juste après un retour ne défait plus d'un coup tout ce que vous aviez fait sans réseau**, chez les autres aussi. Il défait vos gestes d'après ; ceux d'avant se retrouvent dans la Time Machine (`Ctrl+H`).
* **Ce que montre un dossier supprimé reste**, tant qu'un autre dossier ouvre le même tableau.
* **Un canevas partagé garde toujours un onglet.** Si chacun supprime le sien pendant que l'autre est parti, l'un des deux revient, avec tout ce qu'il contient, et Glucose le dit.

**À deux sur le même texte**

* **Un texte court ne se perd plus dans un long.** Vous écriviez « non », l'autre « annonce » : Glucose croyait vos mots déjà là, et ne posait pas votre version à côté. Seuls deux textes identiques n'ont plus de copie.

**Installer sur Mac, toujours à l'essai**

* **Un seul fichier, `Glucose_{version}_mac.zip`**, pour les puces Apple et les Mac Intel. Double-cliquez dessus, puis glissez Glucose dans le dossier Applications.
* **La première ouverture demande trois pas**, parce qu'Apple ne connaît pas Glucose : nous ne payons pas son inscription. Il n'y a rien trouvé de mauvais, et ne dit pas non plus qu'il est sûr.
  1. Ouvrez Glucose : macOS l'arrête. Fermez sa fenêtre, sans le mettre à la corbeille.
  2. Menu Apple › Réglages Système › Confidentialité et sécurité ; descendez jusqu'à « Sécurité », et cliquez « Ouvrir quand même ». Ce bouton reste environ une heure.
  3. Confirmez, avec le mot de passe de votre Mac.
* **Ensuite, un double-clic suffit**, et Glucose vous propose les versions suivantes : un oui, et il se met à jour lui-même. Ouvert depuis Téléchargements, il vous dit de l'y glisser.
* **Vous aviez déjà Glucose sur ce Mac ?** Cette version-là (la 1) ne vous proposera pas celle-ci : téléchargez-la ici, puis remplacez l'ancienne dans Applications.
* **Ce qui est essayé**, sur quatre Mac de GitHub (macOS 15 et 26, puces Apple et Intel) : ouvrir, écrire, rouvrir ; et sur trois d'entre eux, passer d'une version à la suivante ; celui à puce Intel sous macOS 26 y met parfois plusieurs minutes, ou n'y arrive pas (voir les défauts connus). **Ce qui ne l'est pas** : l'application glissée à la main dans Applications, et ces trois pas faits par une main, le pavé tactile, un macOS plus ancien. Si vous avez un Mac, [dites-nous ce que vous voyez](https://github.com/shazamifius/GlucoseGit/discussions).

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci. Une version d'avant la beta.13 ne les ouvre pas, et dans un canevas partagé, elle ne voit pas les textes neufs.

* **Vous venez de la beta.54 ou d'avant ?** Avec la [2.0.4-beta.55](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.55), ce que vous écrivez n'attend plus vos photos, deux versions d'un même texte restent d'habitude l'une à côté de l'autre, et une membrane en « Lire seulement » le reste pour une IA, même rangée dans une autre. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.53 ou d'avant ?** La [2.0.4-beta.54](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.54) ne se ferme plus quand on fait défiler un long texte qui contient un tableau ou un trait, suit un document déplacé pendant qu'on y écrit, finit d'écrire avant qu'Android ne ferme Glucose, et rend une mise à jour interrompue sans danger sous Windows. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.52 ou d'avant, sur un téléphone à puce PowerVR ?** La [2.0.4-beta.53](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.53) n'y dessine plus par Vulkan, par prudence : un de ces téléphones s'est figé en entier. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.49 ou de la beta.48 ?** En revenant dans un canevas partagé, les blocs posés par les autres pouvaient rester invisibles, sans être perdus : c'est réparé depuis la [2.0.4-beta.50](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.50), qui prépare aussi une très grande photo avec bien moins de mémoire. Mettez à jour tous les appareils du partage. Sa page dit tout ce qu'elle a changé.
* **D'une version plus ancienne ?** Mettez à jour tous vos appareils, téléphone compris, surtout ceux qui partagent un canevas : des défauts de sécurité et des textes perdus ont été réparés depuis. [Toutes les versions](https://github.com/shazamifius/GlucoseGit/releases), chacune avec ce qu'elle a changé.

{defauts}
