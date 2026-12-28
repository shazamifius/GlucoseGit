**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.49** — Glucose existe pour Mac, à l'essai ; et il a son icône. En revenant dans un canevas partagé, on voit tout de suite les blocs que les autres ont posés ; et une photo trop grande pour la mémoire de l'appareil s'affiche en plus petit, au lieu de le mettre à genoux. L'écran ne tremble plus après un déplacement à la souris. Il y a bien moins de blocs qui arrivent en retard pendant un déplacement ou un zoom. Et une touche Entrée égarée ne répond plus « Oui » à une question que vous n'avez pas vue venir.

**Sur Mac, à l'essai**

* **Un seul fichier, `Glucose_{version}_mac.zip`**, pour les puces Apple et les Mac Intel. Double-cliquez dessus, puis glissez Glucose dans le dossier Applications.
* **La première ouverture demande trois pas**, parce qu'Apple ne connaît pas Glucose : nous ne payons pas son inscription. Il n'y a rien trouvé de mauvais, et ne dit pas non plus qu'il est sûr.
  1. Ouvrez Glucose : macOS l'arrête. Fermez sa fenêtre, sans le mettre à la corbeille.
  2. Menu Apple › Réglages Système › Confidentialité et sécurité ; descendez jusqu'à « Sécurité », et cliquez « Ouvrir quand même ». Ce bouton reste environ une heure.
  3. Confirmez, avec le mot de passe de votre Mac.
* **Ensuite, un double-clic suffit**, et Glucose vous propose les versions suivantes : un oui, et il se met à jour lui-même. Ouvert depuis Téléchargements, il vous dit de l'y glisser.
* **Vous aviez déjà Glucose sur ce Mac ?** Cette version-là (la 1) ne vous proposera pas celle-ci : téléchargez-la ici, puis remplacez l'ancienne dans Applications.
* **Ce qui est essayé**, sur quatre Mac de GitHub (macOS 15 et 26, puces Apple et Intel) : ouvrir, écrire, rouvrir ; et sur trois d'entre eux, passer d'une version à la suivante ; celui à puce Intel sous macOS 26 y met parfois plusieurs minutes, ou n'y arrive pas (voir les défauts connus). **Ce qui ne l'est pas** : l'application glissée à la main dans Applications, et ces trois pas faits par une main, le pavé tactile, un macOS plus ancien. Si vous avez un Mac, [dites-nous ce que vous voyez](https://github.com/shazamifius/GlucoseGit/discussions).

**Les canevas partagés**

* **Des blocs restaient invisibles au retour** : ce que les autres avaient posé pendant votre absence n'avait que sa lueur, sans fond ni texte, jusqu'à ce que vous changiez quelque chose. Rien n'était perdu. La beta.48 et la beta.49 ont ce défaut : mettez à jour chaque appareil. Sur l'un d'eux en attendant, déplacer un bloc ou en écrire un les ramène tous.

**L'écran**

* **La vue pouvait trembler d'un pixel, sans fin, main immobile**, après un déplacement à la souris. Elle s'arrête maintenant net, et Glucose dort quand rien ne bouge : un portable y gagne de la batterie.

* **Bien moins de blocs arrivent en retard pendant un déplacement ou un zoom**, au pavé tactile et quand la vue vole vers un bloc. Glucose n'en préparait qu'un par image, puis attendait ; il les prépare maintenant à côté, pendant que l'image se dessine, et tous ceux qui sont prêts paraissent ensemble. À l'arrêt, l'écran redevient net plus vite. Sur un appareil lent, un bloc peut encore paraître une image trop tard, et le mouvement peut être un peu moins régulier.

**Les questions de Glucose**

* **Une touche Entrée égarée n'accepte plus rien.** Au premier lancement, Glucose demande s'il peut envoyer son journal technique : une phrase finie par Entrée à ce moment-là répondait « Oui ». De même pour une IA qui demande l'accès, ou une mise à jour. Une question que vous n'avez pas demandée s'ouvre maintenant sans réponse choisie : un clic y répond, ou `Tab` puis `Entrée`. Pour revoir votre choix : la commande « Journal technique… », dans la palette.
* **La question d'une mise à jour ne chasse plus celle qui était ouverte** : elle attend son tour.

**Les photos**

* **Une très grande photo se prépare avec bien moins de mémoire.** Un JPEG ordinaire ou un PNG se lit ligne à ligne : sur un téléphone imité, un PNG de 144 millions de points laisse 945 Mo libres, là où il en restait 17.
* **Si elle ne tient pas en entier, elle s'affiche un peu moins nette**, et reprend sa taille quand la mémoire revient. Le document, lui, la garde toujours entière. Si elle ne tient pas du tout, son cadre le dit.
* **Recadrer, détourer et exporter préviennent** quand ils ne peuvent pas lire une photo à sa taille, au lieu de rendre une image moins bonne sans un mot.
* **Une image abîmée, ou fabriquée exprès, ne remplit plus la mémoire** d'un téléphone.

**Partout**

* **Glucose a son icône**, la même sur tous les systèmes.
* **Un document neuf rouvre où vous étiez**, même si Glucose s'est arrêté net juste après sa création.

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci. Une version d'avant la beta.13 ne les ouvre pas, et dans un canevas partagé, elle ne voit pas les textes neufs.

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
