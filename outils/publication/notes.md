**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.15** — le texte ne tremble plus au téléphone, et des réparations.

* **Au téléphone, le texte ne tremble plus pendant qu'on tape.** À chaque lettre qui élargissait la boîte, l'image d'avant du texte se posait étirée sur la boîte neuve pendant une image ou deux : la première lettre glissait de quelques pixels, puis revenait. Le texte qu'on écrit se redessine désormais dans l'image même de la frappe : il ne bouge plus, la lettre paraît sans attendre, et effacer ne laisse plus d'ombre. Pincer pendant qu'on tape ne fait plus bouger le texte non plus.
* **Une flèche courbe immense** ne fige plus l'affichage : elle ne se calcule que dans ce que l'écran montre.
* **Une membrane démesurée** (dans un fichier abîmé ou posée par une IA) ne ralentit plus chaque image.
* **Un nœud démesuré dans un fichier abîmé** (un post-it, une photo grands comme le monde) ne fait plus fermer Glucose quand on le regarde de très près : il se dessine. Corrigé, pas encore vu dans une vraie fenêtre.
* **Au téléphone, la minicarte ne refait plus ses deux images à chaque lettre** : elle ne se redessine que lorsqu'un pixel de la vignette change, et son cadre plus du tout pendant qu'on tape. Corrigé, pas encore vu au téléphone.
* **Un clic sur un trait fin**, sur un écran à haute densité (un téléphone, un Mac), vise ce que l'écran montre.

**À essayer, si vous le pouvez** : sur le téléphone, un texte neuf, taper lentement et regarder la première lettre, puis effacer quelques lettres ; puis taper dans un texte avec la minicarte visible, et dire si la frappe reste fluide.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; une flèche courbe d'une épaisseur démesurée (dans un fichier abîmé) peut encore figer l'affichage de très près ; au téléphone, un très long texte peut ralentir la frappe ; une photo tournée n'est pas encore bornée par un mur, et un texte qu'on écrit contre un mur le recouvre. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.
