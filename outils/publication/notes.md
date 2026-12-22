**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.19** — une faille de sécurité des canevas partagés est corrigée ; un script s'écrit comme du code et ressort comme son fichier.

**Une faille de sécurité des canevas partagés est corrigée : mettez à jour toutes vos machines.**

**Ce que cette correction vous demande, une seule fois :**
* un dossier du disque, ou une vidéo gardée à côté, posés avant cette version ne se montrent plus d'eux-mêmes : posez-les à nouveau ;
* une tuile de fichier posée avant demande, au premier double-clic, si vous voulez montrer son fichier.

Et chaque fois que vous déplacez un document avec votre gestionnaire de fichiers, ses dossiers du disque et ses vidéos à côté sont à poser à nouveau ; un changement de nom fait dans Glucose les garde.

Vos photos et vos vidéos rangées dans le document ne bougent pas.

**Le reste :**

* **Un script s'écrit comme du code.** Dans un script déposé, `Tab` ajoute un retrait, `Maj+Tab` en retire un, `Entrée` garde celui de la ligne.
* **Un script ressort comme son fichier.** Glissez-le hors de Glucose, dans un dossier ou un logiciel : c'est `joints.py`, avec ce que vous y avez changé. `Ctrl+C` reste du texte. Les `.mel` de Maya se lisent.
* **Un vieux script garde ses accents**, et Glucose dit quand il a changé l'encodage d'un fichier ou coupé un fichier trop long.
* **Une image prise sur une page web** ne peut plus faire demander à Glucose une adresse de votre réseau.

**Vous venez de la beta.17 ?** Tout ce que la [2.0.4-beta.19](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.19) apportait est là aussi : l'image glissée d'une page web, la minicarte à votre taille, l'aimant moins bavard, les `Ctrl+Z` qui ne se perdent plus, tous les onglets au téléphone.

**À essayer, si vous le pouvez** : déposer un script `.py`, y changer une ligne, puis le glisser hors de Glucose dans un dossier, et dire s'il s'ouvre comme avant. Et glisser une image de Pinterest dans Glucose, et dire si elle arrive nette.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; au téléphone, un très long texte peut encore ralentir la frappe ; une photo tournée n'est pas encore bornée par le bord du monde. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.

