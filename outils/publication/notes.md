**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.20** — une membrane choisie avec son contenu ne se vide plus quand on la glisse ; les textes restent à l'écran quand on entre de loin dans une membrane ; une image retouchée puis reposée se montre.

* **Une membrane garde ce qu'elle contient.** Tracer un rectangle autour d'une membrane, puis glisser le tout, faisait sortir ses éléments : ils restaient à leur place, mais ne la suivaient plus. Ils y restent maintenant, sous-membranes comprises. Un élément sorti ainsi avec une version d'avant est à remettre : glissez-le un peu, dans sa membrane.
* **Entrer de loin dans une membrane n'efface plus ses textes.** Vue de très loin, une membrane minimisée où l'on entrait n'affichait plus aucun de ses textes. Ils n'étaient pas perdus : zoomer les ramenait.
* **Une image retouchée se montre.** Reposer un fichier du même nom, changé entre-temps, montrait encore l'ancienne image. Les deux sont là, chacune la sienne.
* **Le nom de vos dossiers ne part plus** avec les images que vous posez dans un canevas partagé. Le tri « Chemin » d'« Ordonner » s'appelle donc « Dossier » : il garde ensemble les images d'un même dossier, sans suivre l'ordre alphabétique des dossiers.
* **Un vieux script ressort identique à son fichier**, même s'il n'est pas en UTF-8 et ne le dit pas. Un signe que son encodage n'a pas le fait passer en UTF-8, et Glucose le dit.

**Vous venez de la beta.19 ou d'avant ? Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20) : mettez à jour toutes vos machines.** Cette correction vous demande, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.

**À essayer, si vous le pouvez** : tracer un rectangle autour d'une membrane et de son contenu, glisser le tout, puis déplacer la membrane seule, et dire si tout la suit. Dézoomer beaucoup, entrer dans une membrane minimisée, et dire si ses textes restent. Et retoucher une image, la reposer sous le même nom, et dire si la nouvelle se montre.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; au téléphone, un très long texte peut encore ralentir la frappe ; une photo tournée n'est pas encore bornée par le bord du monde. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.

