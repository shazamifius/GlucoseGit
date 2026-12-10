**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.11**

* **Étirer, c'est pousser** : tirer la poignée d'un texte, d'une photo ou d'une membrane écarte ce qu'elle rencontre, de proche en proche, sans que rien ne se chevauche ; un seul Ctrl+Z rend tout. Une photo verrouillée est un mur : la poignée s'arrête à l'écart habituel, et rien de ce qu'elle pousse ne finit dessous.
* **Les membranes minimisées** : deux languettes (minimiser, étirer) disent leur état par leur forme, et leur nom et leur effet au survol ; un nœud lâché dans une minimisée garde sa taille vraie ; les flèches, la recherche et la minicarte suivent la place réduite.
* **Les rideaux, vivants** : l'autre espace se dessine pour de vrai dans la bande, et la part de la bande survit à une relance ; le bord de la bande suit la main sans sauter ; une image collée dans un rideau ne reste plus un cadre vide dans la bande ; changer son nom ou sa couleur met à jour la bande de ses rideaux.
* **Dans une membrane** (le focus) : les membranes d'autour restent visibles, sans qu'on puisse les attraper par erreur.
* **Plus aucun texte qui manque** : en revenant d'un onglet, en entrant dans une membrane ou en zoomant vite, un texte qui attend son image montre ses lignes en gris le temps qu'elle arrive, au lieu de disparaître un instant.
* **Les agents** : « quelqu'un attend » a son signe à part sur Collaborer ; « Plus tard » se tait dix minutes par agent ; la porte répond tout de suite quand l'agent n'est pas encore autorisé.
* **Plus rapide** : tirer une poignée contre six mille voisins coûtait 157 ms par mouvement, quelques millisecondes maintenant ; les tuiles se bâtissent sous un budget par image, à toute échelle ; une longue file de photos en retard ne ralentit plus l'image.
* **La sécurité** : une bibliothèque de lecture de JSON mise à jour (une pile qui pouvait déborder sur un JSON profondément imbriqué).

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; une photo poussée saute à sa place au lieu de glisser ; une photo tournée n'est pas encore bornée par un mur, et un texte qu'on écrit contre un mur le recouvre. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.
