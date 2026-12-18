**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.16** — la mise à jour ne se tait plus, et la frappe dans un long texte est plus rapide.

* **Une nouvelle version ne passe plus inaperçue.** Glucose cherchait les versions seulement à son lancement : un téléphone qui le gardait ouvert en arrière-plan pouvait les manquer des heures. Il vérifie désormais aussi quand il revient au premier plan, au plus une fois par heure.
* **Une ligne en haut à droite dit où en est la mise à jour** : « Glucose X disponible · installer » tant qu'elle n'est pas installée (« Plus tard » ne la retire pas ; la toucher rouvre la question), ou, si la vérification échoue, pourquoi : « pas de réseau », « le serveur répond 404 »… ; la toucher réessaie, et elle s'en va d'elle-même à la vérification suivante qui réussit. Vu sur l'ordinateur, pas encore au téléphone.
* **Taper dans un long texte coûte bien moins** : seule la partie du texte qu'une lettre change se redessine. Sur l'ordinateur, une lettre à la fin d'un texte de 4 500 signes passe de 2,4 à 0,3 ms. Cette version mesure ce qu'il en est au téléphone.
* **Une flèche courbe d'une épaisseur démesurée** (dans un fichier abîmé) ne fige plus l'affichage, même de très près.
* **Très loin de l'origine**, de très près, la grille suit de nouveau les nœuds au pixel.
* **Le cadre en pointillés d'une photo introuvable** reste visible de très près, au lieu de disparaître ou de devenir un trait plein.
* **Un nœud posé contre le bord du monde** glisse dedans au lieu de le dépasser.

**À essayer, si vous le pouvez** : sur le téléphone, passer en mode avion puis ouvrir Glucose : en haut à droite, « mise à jour : pas de réseau · réessayer » ; remettre le réseau et toucher la ligne : elle doit disparaître. Puis taper dans un long texte, et dire si la frappe reste fluide.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; au téléphone, un très long texte peut encore ralentir la frappe ; une photo tournée n'est pas encore bornée par le bord du monde, et un texte qu'on écrit contre ce bord le dépasse. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.
