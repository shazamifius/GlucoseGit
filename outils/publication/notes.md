**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.21** — la minicarte ne saute plus quand on se déplace ou qu'on zoome ; l'aimant propose une place au lieu de tirer la main ; les scripts ont des numéros de ligne et des couleurs, et s'enregistrent dans leur fichier ; les copies de secours se demandent.

* **La minicarte ne bouge plus.** Elle montre tout le tableau, au milieu, et reste en place ; seul le rectangle de ce que vous regardez se déplace. Loin de tout, une marque au bord dit de quel côté vous êtes, et un clic dessus vous ramène.
* **L'aimant propose, vous décidez.** Ce que vous déplacez ou agrandissez suit la main au pixel près. Près d'une ligne, une silhouette pâle montre la place alignée : lâcher l'accepte. Pour la refuser, arrêtez-vous, voyez-la, puis bougez encore.
* **Les scripts se lisent mieux.** Chaque ligne a son numéro, et le code a des couleurs. Le fond d'un script est d'un seul tenant, sans filets entre les lignes.
* **Un script s'enregistre dans son fichier.** « Enregistrer le script… » écrit dans le fichier d'où il vient, ou là où vous choisissez. Glucose demande la première fois, puis chaque fois que quelqu'un d'autre a changé le texte ou le fichier, et garde l'ancien contenu.
* **Un fichier se glisse depuis VS Code**, sous Linux et sous Windows : il se pose en script, sous son vrai chemin. Sous Windows, VS Code n'en donne qu'un à la fois ; pour un dossier ou un onglet, Glucose dit quoi faire.
* **Une organisation peut couper ce qui sort de Glucose** (mises à jour, partage, IA, images du web…), en tout ou en partie, pour tout un poste, et l'utilisateur ne peut pas le rallumer : [le mode d'emploi](https://github.com/shazamifius/GlucoseGit/blob/main/INSTITUTION.md).
* **Une IA peut recevoir l'accès « pour cette fois »**, en lecture seule ou en écriture : fermer Glucose le termine. La liste des accès dit les droits et la durée de chacun.
* **« Disposer en colonnes »** range tout le tableau quand rien n'est choisi, et une membrane rangée écarte ses voisins au lieu de monter dessus.
* **Entré dans une membrane minimisée**, la minicarte la montre à sa taille vraie. Un nœud lâché dans une membrane minimisée n'en couvre plus un autre.
* **Ranger une note dans un dossier** garde le nom de qui l'a écrite.
* **Les copies de secours se demandent.** Alléger ou réparer un document garde d'abord une copie entière du fichier d'avant. Glucose demande maintenant ce qu'elle devient : la garder trois jours, l'enregistrer ailleurs, ou la supprimer. Si une ancienne copie attend, la question paraît au lancement ; elle peut attendre, et rien ne se supprime sans votre réponse.
* **Le tiroir « Plugins » ne montre plus que ce qui marche** : installer un plugin, voir ceux qui le sont.
* **Sous Windows, un lien glissé de Firefox** ne pose plus une deuxième tuile, « Zone.Identifier ».
* **Sous Windows, `glucose.exe` dit son nom et sa version** dans ses propriétés.
* **La demande d'accès d'une IA est mieux protégée** : si vous avez ouvert la porte des IA, mettez à jour.
* **Une IA que vous laissez travailler** ne se trompe plus de place dans une membrane minimisée, peut retirer un dossier, et voit la première image d'une vidéo.

**Vous venez de la beta.19 ou d'avant ? Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20) : mettez à jour toutes vos machines.** Cette correction vous demande, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.

**À essayer, si vous le pouvez**, dans cet ordre : se déplacer et zoomer loin, au téléphone et à l'ordinateur, et dire si la minicarte reste en place. Puis glisser un nœud près d'un autre : voyez-vous la silhouette ? Lâcher dessus ; puis recommencer et poser juste à côté, en s'arrêtant avant de bouger encore. Enfin, donner à une IA l'accès « pour cette fois », et dire si la question est claire.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; au téléphone, un très long texte peut encore ralentir la frappe ; une photo tournée n'est pas encore bornée par le bord du monde. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.

