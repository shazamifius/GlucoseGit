**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.24** — au téléphone, un très long texte ne peut plus s'effacer ; un fichier se glisse depuis VS Code ; une organisation peut couper ce qui sort de Glucose ; zoomer près d'une grande membrane ne ralentit plus à cause de son titre.

* **Au téléphone et à la tablette, un très long texte pouvait s'effacer. C'est réparé : mettez votre téléphone à jour.** Sous Android, dans toutes les versions jusqu'à la beta.24, toucher deux fois un texte de plus de 65 535 octets (environ 60 000 lettres) pour l'écrire pouvait le vider d'un coup, ou n'y laisser entrer aucune lettre. Un texte plus court n'a jamais été touché, et l'ordinateur non plus.
  **Si cela vous est arrivé, votre texte est encore dans le document** : appui long sur le fond, « Palette de commandes… », touchez « Time Machine », puis la réglette, un peu avant la fin ; quand le texte réapparaît, « Restaurer cet état ». Juste après l'accident, « Annuler » suffit.
* **Un fichier se glisse depuis VS Code**, sous Linux et sous Windows : il se pose en script, sous son vrai chemin. Sous Windows, VS Code n'en donne qu'un à la fois ; pour un dossier ou un onglet, Glucose dit quoi faire.
* **Une organisation peut couper ce qui sort de Glucose** (mises à jour, partage, IA, images du web…), en tout ou en partie, pour tout un poste, et l'utilisateur ne peut pas le rallumer : [le mode d'emploi](https://github.com/shazamifius/GlucoseGit/blob/main/INSTITUTION.md).
* **Zoomer près d'une grande membrane est plus fluide.** Son titre, plus grand que la fenêtre, se redessinait lentement à chaque image ; la carte graphique s'en charge. Au téléphone aussi : dites-nous si vous le sentez.
* **Une membrane garde sa taille à la réouverture.** Quand l'ouverture d'un document l'avait allongée et que vous en sortiez un texte, elle pouvait revenir trop courte. Aucun texte n'était déplacé ni perdu.
* **Changer de nom, puis `Ctrl+Z`**, ne rend plus l'ancien nom à vos rideaux.
* **Une photo tournée ou agrandie tout au bord du monde** y reste entière.
* **Sous Windows, un lien glissé de Firefox** ne pose plus une deuxième tuile, « Zone.Identifier ».

**Vous venez de la beta.19 ou d'avant ? Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20) : mettez à jour toutes vos machines.** Cette correction vous demande, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.

**À essayer, si vous le pouvez** : zoomer et dézoomer près d'une grande membrane, au téléphone surtout, et dire si l'image suit vos doigts. Puis, à l'ordinateur, glisser un fichier depuis la liste de VS Code.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; au téléphone, zoomer peut encore ralentir par moments, et une image peut attendre un dixième de seconde en écrivant au milieu d'un texte de plus de 20 000 caractères.

