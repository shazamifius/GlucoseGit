**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.24** — au téléphone, un très long texte ne peut plus s'effacer, et tous les champs se tapent ; ce que vous partagez depuis une autre application se pose dans Glucose ; un canevas d'Obsidian s'importe ; sans carte graphique, Glucose est plus fluide.

* **Au téléphone et à la tablette, un très long texte pouvait s'effacer. C'est réparé : mettez votre téléphone à jour.** Sous Android, dans toutes les versions jusqu'à la beta.24, toucher deux fois un texte de plus de 65 535 octets (environ 60 000 lettres) pour l'écrire pouvait le vider d'un coup, ou n'y laisser entrer aucune lettre. Un texte plus court n'a jamais été touché, et l'ordinateur non plus.
  **Si cela vous est arrivé, votre texte est encore dans le document** : appui long sur le fond, « Palette de commandes… », touchez « Time Machine », puis la réglette, un peu avant la fin ; quand le texte réapparaît, « Restaurer cet état ». Juste après l'accident, « Annuler » suffit.

**Ce que vous pouvez faire de plus**

* **Au téléphone, partager un texte vers Glucose** : une phrase choisie dans une page se pose avec l'adresse de sa page. Les images et les liens se partageaient déjà.
* **Au téléphone, garder ses documents ailleurs que dans Glucose.** Android les efface si vous désinstallez l'application : « Garder mes documents hors de Glucose… », dans les réglages, en envoie une copie où vous voulez.
* **Importer un canevas d'Obsidian** (un fichier `.canvas`) : il s'ouvre dans un onglet neuf, et un seul `Ctrl+Z` le retire. Glucose dit ce qu'il n'a pas pu reprendre.
* **Un fichier se glisse depuis VS Code**, sous Linux et sous Windows : il se pose en script, sous son vrai chemin. Sous Windows, VS Code n'en donne qu'un à la fois ; pour un dossier ou un onglet, Glucose dit quoi faire.
* **Garder dans le document les photos d'un dossier du disque** : clic droit sur le dossier, « Garder ses photos dans le document ». Il s'emporte alors avec elles.
* **Choisir tout ce qui est relié** : clic droit sur un nœud ou une flèche, et tout ce que les flèches relient, de proche en proche, est choisi.
* **Les émojis composés s'affichent entiers** : une famille (👨‍👩‍👧), un drapeau, une couleur de peau.
* **Une organisation peut couper ce qui sort de Glucose** (mises à jour, partage, IA, images du web…), en tout ou en partie, pour tout un poste, et l'utilisateur ne peut pas le rallumer : [le mode d'emploi](https://github.com/shazamifius/GlucoseGit/blob/main/INSTITUTION.md).

**Ce qui va mieux**

* **Sans carte graphique, Glucose est plus fluide** : il dessine lui-même, au lieu de passer par une carte que le système imite.
* **Écrire un texte sous Linux ne vide plus la batterie** : un cœur du processeur tournait sans arrêt, sans rien faire.
* **Zoomer près d'une grande membrane est plus fluide.** Son titre, plus grand que la fenêtre, se redessinait lentement à chaque image ; la carte graphique s'en charge. Au téléphone aussi : dites-nous si vous le sentez.

**Ce qui est réparé**

* **Au téléphone** : le clavier sort pour chaque champ (le nom d'un onglet, d'un domaine, un nombre…), et Entrée le valide ; un nom trop long reste dans son champ ; copier un très long texte marche.
* **Sous Windows**, une mise à jour ne peut plus attendre sans fin : elle dit quel programme tient Glucose ouvert, et « Annuler » garde la version d'avant.
* **Coller ou importer des nœuds dont le domaine porte un nom déjà pris** : Glucose demande si c'est le même sujet, au lieu d'en créer un second sans le dire.
* **Une photo sortie d'un dossier du disque, puis retouchée**, se montre à jour partout.
* **Une membrane garde sa taille à la réouverture.** Quand l'ouverture d'un document l'avait allongée et que vous en sortiez un texte, elle pouvait revenir trop courte. Aucun texte n'était déplacé ni perdu.
* **Changer de nom, puis `Ctrl+Z`**, ne rend plus l'ancien nom à vos rideaux.
* **Une photo tournée ou agrandie tout au bord du monde** y reste entière.
* **Sous Windows, un lien glissé de Firefox** ne pose plus une deuxième tuile, « Zone.Identifier ».

**Vous venez de la beta.19 ou d'avant ? Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20) : mettez à jour toutes vos machines.** Cette correction vous demande, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.

**À essayer, si vous le pouvez** : au téléphone, partager une phrase depuis votre navigateur vers Glucose, et zoomer près d'une grande membrane en regardant si l'image suit vos doigts.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; sur les très grandes cartes, le zoom a encore des à-coups ; au téléphone, zoomer peut encore ralentir par moments, et une image peut attendre un dixième de seconde en écrivant au milieu d'un texte de plus de 20 000 caractères.

