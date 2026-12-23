**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, macOS, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.26** — coller un tableau Pinterest d'un geste, ouvrir un dessin d'Excalidraw, et au téléphone, le geste retour qui referme ce qui est ouvert.

**Ce que vous pouvez faire de plus**

* **Coller l'adresse d'un tableau Pinterest** : ses images se posent d'un coup, rangées dans une membrane à son nom, chacune ouvrant sa page. Ce sont les plus récentes : Pinterest n'en donne pas plus, environ 25. L'adresse courte de l'application, `pin.it/…`, marche aussi. Le tableau doit être public.
* **Importer un dessin d'Excalidraw** (un fichier `.excalidraw`) : il s'ouvre dans un onglet neuf, et un seul `Ctrl+Z` le retire. Une boîte et son texte deviennent un post-it, un cadre une membrane, et les flèches restent tenues à leurs deux bouts.
* **Au téléphone, le geste retour** referme ce qui est ouvert, le plus récent d'abord : un menu, un tiroir, une saisie. Dans un dossier, il remonte.
* **Sous Linux, voir ses documents dans l'explorateur de fichiers** : un `.glucose` montre une miniature de son tableau, quand Glucose vient d'un paquet `.deb` ou `.rpm`.

**Ce qui va mieux**

* **`Ctrl+Z` va droit au geste utile** : il ne s'arrête plus sur chaque sélection, et une note posée puis écrite se défait d'un coup.
* **Vos canevas partagés s'effacent du serveur** quand vous le demandez. Ce que le serveur garde, et ce qu'il efface, est écrit en clair.
* **[Où va Glucose](https://github.com/shazamifius/GlucoseGit/blob/main/OU-VA-GLUCOSE.md)** : ce qui vient, et dans quel ordre.

**Ce qui est réparé**

* **Dans un canevas partagé, le travail fait sans réseau pouvait disparaître au retour.** Il suffisait d'avoir mis un élément devant ou derrière un autre, hors ligne. C'est réparé, et si Glucose ne sait pas remettre un élément à sa place, il le garde et vous le dit. Un travail disparu ainsi est encore dans la Time Machine (`Ctrl+H`) de l'appareil où il a été écrit : reculez jusqu'au geste d'avant le retour du réseau, puis « Restaurer cet état ». Restaurer défait aussi ce que les autres ont fait depuis : copiez vos textes, annulez jusqu'à ce qu'ils repartent, et collez-les. Encore connu : l'ordre changé hors ligne n'est pas gardé, l'élément revient devant ou derrière comme avant.
* **Dans un canevas partagé, un rideau personnel pouvait partir chez les autres participants** : après un travail sans réseau, quand un envoi se perdait en route, ou quand l'un d'eux retirait la membrane où il vit, sans savoir qu'il y était. Plus rarement, ce qu'on y avait écrit sans réseau pouvait disparaître ; c'est encore dans la Time Machine. C'est réparé, et la membrane revient : si vous partagez des canevas, mettez à jour tous vos appareils.

**À essayer, si vous le pouvez** : coller l'adresse d'un de vos tableaux Pinterest dans Glucose.

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** Un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne, et dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs.

* **Vous venez de la beta.24 ou d'avant, au téléphone ou à la tablette ?** Un très long texte (plus de 60 000 lettres environ) pouvait s'effacer quand on l'ouvrait pour l'écrire ; c'est réparé depuis la [2.0.4-beta.25](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.25), dont la page dit comment retrouver le vôtre.
* **De la beta.19 ou d'avant ?** Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20). Glucose vous demandera, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.
* **De la beta.13 ou d'avant ?** Une fenêtre de l'ancienne version et une de la nouvelle ne se préviennent pas quand elles ouvrent le même document.
* **De la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8. Un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis ; sur les très grandes cartes, le zoom a encore des à-coups ; au téléphone, zoomer peut ralentir par moments, et la vitesse d'écriture au milieu d'un très long texte n'a pas encore été mesurée sur un vrai appareil.
