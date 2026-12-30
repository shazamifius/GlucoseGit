**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.53** — Glucose suit un fichier qui bouge, et finit d'écrire avant qu'Android ne le ferme ; défaire à plusieurs est plus sûr ; et une IA qui range ne fige plus l'image.

**Vos données**

* **Un document déplacé pendant que vous y écrivez se suit**, sous Linux et Android : son titre change avec lui. Mis à la corbeille, Glucose vous le dit, et un bouton le remet à sa place.
* **Sur un disque réseau qui ne sait pas réserver un fichier**, deux fenêtres pouvaient écrire dans le même document et abîmer son histoire. La seconde l'ouvre maintenant sans y écrire. Entre deux ordinateurs, Glucose ne peut pas le voir : il vous prévient.
* **Sous Android, passer à une autre application attend que votre dernier geste soit écrit** (trois secondes au plus). Android pouvait fermer Glucose juste avant.
* **Sous Windows, une mise à jour interrompue laisse le Glucose d'avant, entier.** Disque plein ou installeur arrêté, il n'en restait parfois qu'un morceau. Les noms très longs, les dossiers profonds et les fichiers tenus par un autre programme passent aussi.
* **La Time Machine ne montre plus les notes du document d'avant**, et « Retirer » écrit dans le bon fichier.
* **La copie en Markdown se retente** après un échec.
* **Couper ne retire plus un dossier choisi avec d'autres blocs** : une copie n'en emporte pas, et le coller ne le rendait pas. Il reste, et Glucose le dit.

**À plusieurs**

* **Annuler un geste qui touchait plusieurs blocs va au bout**, même si un autre en avait supprimé un : quand ce bloc revient, refaire puis annuler le reprend aussi. Si un autre a supprimé tout ce que le geste touchait, Glucose le dit, avec son nom.
* **Un bloc récrit par quelqu'un pendant que vous y tapez se dit**, une fois, sans que rien bouge sous vos doigts. Vos mots et les siens sont dans la Time Machine.
* **Donner un accès à une IA pour tout un canevas partagé**, que n'importe lequel de ses administrateurs peut reprendre : cet écran paraîtra de lui-même quand notre serveur sera mis à jour. D'ici là, rien ne change.

**L'écran**

* **Annuler ne vous fait plus quitter l'onglet que vous regardez.**
* **Une IA qui range beaucoup de blocs ne fige plus l'image** : elle pouvait s'arrêter une demi-seconde.
* **Les coins d'un bloc qui grandit pendant qu'on y écrit** restent dans son contour.
* **Les membranes et les flèches demandent moins à la carte graphique**, sans rien changer à l'image. Une racine carrée très grande, vue de près, ne prend plus toute la mémoire.
* **Derrière une autre application, Glucose se rendort** au lieu de continuer à tourner.
* **Si la carte graphique s'arrête**, Glucose continue sans elle, plus lentement, et vous le dit. L'image restait figée.

**La barre du haut et les mises à jour**

* **« Pas de réseau » ne reste plus affiché** : une recherche de mise à jour que vous n'avez pas demandée se tait, et se refait seule plus tard, quand vous revenez dans Glucose. Le journal technique, si vous l'avez accepté, repart aussi à ce moment-là.
* **Aucun message n'y prend plus la place de vos onglets.** Faute de place, une nouvelle version n'y laisse qu'une flèche, « ↑ », qui se touche.
* **Une mise à jour ne s'installe que si sa signature nomme la version annoncée.**

**Et aussi**

* **Chercher deux mots** trouve d'abord ceux qui se suivent.
* **Sous Android, toucher un fichier `.glucose`** l'ouvre. C'est une copie : l'original, dans l'autre application, ne change pas. Des photos envoyées vers Glucose par « Partager » se posent même si Android l'a fermé en route, quand vous le rouvrez depuis les applications récentes.
* **Un plugin qui n'a pas tous ses fichiers facultatifs s'installe**, l'exemple compris.
* **Une IA peut changer un passage** sans récrire tout le bloc, et relit bien moins pour savoir ce qui a changé.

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

* **Vous venez de la beta.52 ou d'avant, sur un téléphone à puce PowerVR ?** La [2.0.4-beta.53](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.53) n'y dessine plus par Vulkan, par prudence : un de ces téléphones s'est figé en entier. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.49 ou de la beta.48 ?** En revenant dans un canevas partagé, les blocs posés par les autres pouvaient rester invisibles, sans être perdus : c'est réparé depuis la [2.0.4-beta.50](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.50), qui prépare aussi une très grande photo avec bien moins de mémoire. Mettez à jour tous les appareils du partage. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.48 ou d'avant ?** La [2.0.4-beta.49](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.49) rend ce que vous écriviez dans un nœud qu'un autre supprime, et ouvre un onglet supprimé dans la Time Machine. Mettez à jour tous les appareils du partage. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.47 ou d'avant ?** La [2.0.4-beta.48](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.48) montre geste par geste ce que les autres ont fait en votre absence, et parcourt mille photos sans que l'image s'arrête. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.41 ou d'avant ?** La [2.0.4-beta.47](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.47) empêche un mot écrit dans une case de storyboard de se perdre à deux, rend ce qu'un autre écrivait quand on annule une suppression, et apporte le bouton « Ranger ». Mettez à jour tous les appareils du partage : un appareil resté sur une version d'avant peut encore effacer un de ces mots. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.39, de la beta.38 ou de la beta.37 ?** Elles pouvaient se figer, à la main comme par une IA : c'est réparé depuis la [2.0.4-beta.41](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.41), dont la page dit tout ce qu'elle a changé.
* **D'avant la beta.38 ?** La [2.0.4-beta.38](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.38) a réparé un texte en cours de frappe qui pouvait se perdre et un canevas partagé rouvert qui restait hors de sa salle, et rendu les canevas partagés plus solides : mettez à jour tous les appareils du partage. Si vous aviez donné « Tout le document… » à une IA, Glucose vous reposera la question, une fois par document. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.33 ou d'avant ?** Le nom de vos photos partait avec elles dans un canevas partagé : il reste chez vous depuis la [2.0.4-beta.34](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.34), dont la page dit tout ce qu'elle a changé.
* **Vous venez de la beta.32 ou d'avant ?** Glucose pouvait se fermer d'un coup pendant qu'une IA rangeait vos nœuds : c'est réparé depuis la [2.0.4-beta.33](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.33), dont la page dit tout ce qu'elle a changé.
* **Vous venez d'une version d'avant la beta.32 ?** La [2.0.4-beta.32](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.32) a réparé plusieurs défauts de sécurité et des textes qui pouvaient se perdre ; sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.27 ou d'avant ?** Un document privé pouvait entrer dans un canevas partagé : c'est réparé depuis la [2.0.4-beta.28](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.28), dont la page dit tout ce qu'elle a changé.
* **Vous venez de la beta.24 ou d'avant, au téléphone ou à la tablette ?** Un très long texte (plus de 60 000 lettres environ) pouvait s'effacer quand on l'ouvrait pour l'écrire ; c'est réparé depuis la [2.0.4-beta.25](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.25), dont la page dit comment retrouver le vôtre.
* **De la beta.19 ou d'avant ?** Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20). Glucose vous demandera, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.
* **De la beta.13 ou d'avant ?** Une fenêtre de l'ancienne version et une de la nouvelle ne se préviennent pas quand elles ouvrent le même document.
* **De la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8. Un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

{defauts}
