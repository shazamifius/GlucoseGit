**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.14** — la Time Machine, la poussée, et des réparations.

* **La Time Machine ne met plus le présent en pause.** Pendant qu'on regarde un état passé, le document continue de vivre : un canevas partagé reçoit les gestes des autres, une IA peut poser des nœuds, l'enregistrement continue ; on les retrouve en revenant. Un geste tenté dans le passé est refusé, et Glucose le dit : « Restaurer cet état » le reprend, Ctrl+Z le défait, Échap revient au présent.
* **La poussée** : un nœud qui grandit écarte ce qu'il recouvre de neuf, du côté où il a grandi, et seulement sur l'axe où le voisin est le moins enfoncé ; ce qui se chevauchait déjà ne bouge pas. « Ordonner » pousse par la même règle. Une membrane grandit des quatre côtés pour garder ce qu'on y pousse. Le titre d'une membrane compte : il ne recouvre plus le nœud qui la pousse.
* **Où se pose un nœud** dont on n'a pas dit la place (celui d'une IA) : la place libre la plus proche, cherchée d'une seule façon.
* **Ouvrir et enregistrer, sous Linux** : sans portail de sélecteur de fichiers, Glucose demande à zenity, puis à kdialog, avant de vous demander de taper un chemin. « Enregistrer sous » n'écrase plus sans votre accord un fichier dont le nom change après le choix (« essai » quand « essai.glucose » existe).
* **Rejoindre un canevas partagé** : les textes reçus prennent la hauteur de leur texte, comme à l'ouverture d'un fichier ; un texte ne déborde plus de sa membrane.
* **Le journal technique** (seulement si vous avez accepté de l'envoyer) dit comment les images se succèdent et combien de temps la main attend son image. `TELEMETRIE.md` dit exactement ce qui part.

**À essayer, si vous le pouvez** : la Time Machine pendant qu'une IA ou un autre appareil travaille ; tirer un nœud contre ses voisins, dans une membrane titrée ; sous Linux sans portail, « Ouvrir ».

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; une photo tournée n'est pas encore bornée par un mur, et un texte qu'on écrit contre un mur le recouvre. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.
