**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Quel fichier prendre ?** Windows : `setup.exe`. Mac : `mac.zip`. Android : `android.apk`. Linux : `AppImage` partout, ou `.deb` pour Debian et Ubuntu, `.rpm` pour Fedora. Les autres, dont les `.sig`, servent à Glucose lui-même : ne les téléchargez pas.

**Ce qui change depuis la 2.0.4-beta.55** — une interface plus calme, à l'essai, et d'autres lumières. Rien ne s'allume sans vous.

**Si vous venez d'avant** : votre écran reste celui que vous connaissez, et vos documents sont les mêmes dans les deux interfaces.

* **L'interface neuve : *Réglages → Essais…*** Six mots en bas, le nom du document en haut, le reste rangé derrière. **On en revient au même endroit** : la même ligne l'éteint, tout de suite. « L'ancienne interface », sous le nom du document, aussi. Elle peut encore changer ; au téléphone, nous ne l'avons touchée que sur un appareil imité.
* **D'autres lumières, au même endroit** : une fenêtre éclairée derrière le texte choisi, un papier clair, la trace de ce qu'on a effacé… Tout est éteint au départ.
* **Relier est plus simple.** L'outil Flèche en main, touchez un texte, puis l'autre. Ou tirez le « + » qui paraît à côté du bloc choisi.
* **Un texte peut changer de contour** : rond, carré, pointillé ou nu, à côté des couleurs. Un document qui en porte un ne s'ouvre plus avec une version d'avant la beta.55.
* **Chercher trouve aussi un mot mal écrit**, montre vos notes avant celles des IA, et trouve ce que Glucose sait faire. Sa dernière ligne, « Allumer », éclaire tous les textes qui portent le mot.
* **« 2 réponses »** vous dit qu'on a répondu à un de vos textes, et vous y mène.
* **Un texte reçu pendant que Glucose était derrière une autre application ne revient plus en double sous votre nom.**
* **Une photo partagée vers Glucose depuis le téléphone ne se perd plus** si Android le ferme avant qu'elle soit enregistrée : elle est là à l'ouverture suivante.
* **Ce que vous choisissez part seul.** Exporter un texte en Markdown emportait tout le tableau. Exporter une membrane emporte tout ce qu'elle contient.
* **`Ctrl+Z` dans un texte ne reprend que ce que vous venez d'écrire là.** Un seul effaçait aussi ce que vous aviez écrit plus loin.
* **Un post-it grandit quand on y écrit**, et un texte coupé dit combien de lignes manquent.

**Installer sur Mac, toujours à l'essai**

* **Un seul fichier, `Glucose_{version}_mac.zip`**, pour les puces Apple et les Mac Intel. Double-cliquez dessus, puis glissez Glucose dans le dossier Applications.
* **La première ouverture demande trois pas**, parce qu'Apple ne connaît pas Glucose : nous ne payons pas son inscription. Il n'y a rien trouvé de mauvais, et ne dit pas non plus qu'il est sûr.
  1. Ouvrez Glucose : macOS l'arrête. Fermez sa fenêtre, sans le mettre à la corbeille.
  2. Menu Apple › Réglages Système › Confidentialité et sécurité ; descendez jusqu'à « Sécurité », et cliquez « Ouvrir quand même ». Ce bouton reste environ une heure.
  3. Confirmez, avec le mot de passe de votre Mac.
* **Ensuite, un double-clic suffit**, et Glucose vous propose les versions suivantes : un oui, et il se met à jour lui-même. Ouvert depuis Téléchargements, il vous dit de l'y glisser.
* **Vous aviez déjà Glucose sur ce Mac ?** Cette version-là (la 1) ne vous proposera pas celle-ci : téléchargez-la ici, puis remplacez l'ancienne dans Applications.
* **Ce qui est essayé**, sur quatre Mac de GitHub (macOS 15 et 26, puces Apple et Intel) : ouvrir, écrire, rouvrir ; et sur trois d'entre eux, passer d'une version à la suivante ; celui à puce Intel sous macOS 26 y met parfois plusieurs minutes, ou n'y arrive pas (voir les défauts connus). **Ce qui ne l'est pas** : l'application glissée à la main dans Applications, et ces trois pas faits par une main, le pavé tactile, un macOS plus ancien. Si vous avez un Mac, [dites-nous ce que vous voyez](https://github.com/shazamifius/GlucoseGit/discussions).

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci, sauf ceux où vous avez choisi un contour : il leur faut la beta.55. Une version d'avant la beta.13 n'en ouvre aucun, et dans un document partagé, elle ne voit pas les textes neufs.

* **Vous venez de la beta.54 ou d'avant ?** Depuis la [2.0.4-beta.55](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.55), ce que vous écrivez au téléphone n'attend plus vos photos, deux personnes qui récrivent le même texte gardent leurs deux versions, et chaque document a sa conversation avec l'IA. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.53 ou d'avant ?** La [2.0.4-beta.54](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.54) ne se ferme plus quand on fait défiler un long texte qui contient un tableau ou un trait, suit un document déplacé pendant qu'on y écrit, finit d'écrire avant qu'Android ne ferme Glucose, et rend une mise à jour interrompue sans danger sous Windows. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.52 ou d'avant, sur un téléphone à puce PowerVR ?** La [2.0.4-beta.53](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.53) n'y dessine plus par Vulkan, par prudence : un de ces téléphones s'est figé en entier. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.49 ou de la beta.48 ?** En revenant dans un document partagé, les blocs posés par les autres pouvaient rester invisibles, sans être perdus : c'est réparé depuis la [2.0.4-beta.50](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.50), qui prépare aussi une très grande photo avec bien moins de mémoire. Mettez à jour tous les appareils du partage. Sa page dit tout ce qu'elle a changé.
* **D'une version plus ancienne ?** Mettez à jour tous vos appareils, téléphone compris, surtout ceux qui partagent un document : des défauts de sécurité et des textes perdus ont été réparés depuis. [Toutes les versions](https://github.com/shazamifius/GlucoseGit/releases), chacune avec ce qu'elle a changé.

{defauts}
