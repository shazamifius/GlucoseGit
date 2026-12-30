**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.52** — sur certains téléphones, Glucose n'utilise plus le moteur graphique qui peut les figer ; sous Linux, l'image ne tremble plus sur un écran rapide ; et la porte aux IA, une fois fermée, le reste.

**Les téléphones à puce graphique PowerVR**

* **Glucose y dessine maintenant par OpenGL au lieu de Vulkan** (les PowerVR d'avant la série CXT). Un téléphone à puce BXM-8-256 s'est figé en entier pendant que Glucose y tournait : écran noir, vingt secondes sur le bouton pour le rallumer. Nous n'avons pas prouvé que Vulkan en est la cause. C'est une prudence, la même que celle de Flutter, qui sert à dessiner beaucoup d'applications. Rien à régler : cela se fait seul à l'ouverture, et vos documents ne changent pas.
* **Vulkan reste possible**, dans « Réglages », après une phrase qui dit le risque. S'il n'est pas gardé, Glucose l'oublie à l'ouverture suivante.
* **Sur tous les appareils, Glucose attend que la carte graphique ait rendu ses images avant de lui en donner d'autres.**
* **Sur tous les appareils, deux calculs du dessin, celui des lettres et celui des flèches, ont maintenant une limite.** Un nombre mal lu dans la mémoire de la carte graphique aurait pu les faire tourner sans fin. Nous ne l'avons jamais vu arriver : c'est une protection, pas la cause trouvée.
* **Votre téléphone se fige encore avec Glucose ?** [Dites-le-nous](https://github.com/shazamifius/GlucoseGit/discussions), avec son modèle : c'est ce qui nous manque.

**L'écran**

* **Sous Linux avec Wayland, sur un écran de plus de 60 images par seconde, le canevas ne tremble plus quand on s'arrête net.** Glucose croyait l'écran à 60 images par seconde et n'avançait pas du même pas à chaque image. Il lit maintenant la vraie cadence de l'écran où sa fenêtre se trouve, et la relit quand elle en change.
* **Entrer dans une membrane tient, même si l'ordinateur s'arrête un instant à ce moment-là.** Glucose pouvait vous en faire ressortir aussitôt.

**La porte aux IA**

* **Fermée, elle le reste, même quand le disque refuse d'écrire.** Sur un disque plein, elle pouvait se rouvrir seule au lancement suivant. Glucose le dit, et réessaie jusqu'à ce que ce soit écrit.
* **Si elle ne peut pas s'ouvrir pour la même raison, Glucose le dit** au lieu de ne rien montrer.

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
