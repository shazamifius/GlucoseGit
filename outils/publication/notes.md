**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.12** — une version de réparations : presque tout ce qui suit est un problème trouvé, par vous ou par nous, et réparé.

* **Les flèches** : deux flèches qui contournent le même bloc passent chacune sur sa voie, côte à côte, au lieu de se confondre en un seul trait ; une flèche ne saute plus d'un chemin à l'autre quand la vue bouge (vu sous Windows) ; et le tracé d'une flèche ne dépend plus de l'endroit où l'on regarde : de près ou de loin, il est le même.
* **La lueur suit le texte** qu'on glisse, au lieu de rester un instant à sa place d'avant.
* **La mini-carte** : sur le téléphone, elle ne saute plus quand on zoome ; ses textes prennent la couleur de leur halo au lieu d'être des taches blanches ; un message s'y pose comme une barre, au-dessus d'elle.
* **Vos données** : dupliquer le document ouvert s'arrête et le dit si la copie échoue ; une copie ou un changement de nom ne recouvre jamais un fichier qui porte déjà ce nom (même sur le Mac) ; renommer le document ouvert n'écrase plus rien ; une écriture refusée (un disque plein) ne passe plus pour faite ; la clé de la porte des agents ne s'écrit plus lisible un instant.
* **La main** : Maj ajoute et Ctrl retire à la sélection, tenus au moment du clic ; Échap pendant un glisser rend les nœuds à leur place, et rien d'autre ; tourner un nœud se fait juste hors d'un coin, sans touche ; revenu du clavier, le premier clic agit au lieu d'être avalé (aussi sur le Mac).
* **Le partage** : un geste qui ne pouvait pas partir n'est plus perdu sans rien dire ; un appareil pas à jour, une fois mis à jour, n'efface plus un geste des autres ; le contenu d'un rideau personnel ne quitte plus l'appareil où il est né, et les autres n'en voient plus la languette ; le dialogue de la porte, resté ouvert, dit le lien d'à présent.
* **Le téléphone en arrière-plan** n'empile plus rien en mémoire, écran éteint.
* **La Time Machine** : un accord « Toujours » donné à un agent ne s'oublie plus après un voyage dans le passé.
* **Les agents** : la vérification d'un tableau juge les flèches telles que l'écran les dessine, chacune sur sa voie.

**À essayer, si vous le pouvez** : sur le téléphone, une journée normale — la batterie, et si le système gèle ou ferme Glucose ; la mémoire, écran éteint ; des flèches côte à côte autour d'un même bloc. Le texte qui tremble quand sa boîte grandit (on le cherche encore : dites-nous s'il tremble toujours), la lueur d'un texte qu'on glisse, les couleurs de la mini-carte. Au partage : un geste fait pendant une coupure, et un appareil resté en arrière puis mis à jour.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; une photo tournée n'est pas encore bornée par un mur, et un texte qu'on écrit contre un mur le recouvre. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.

**Mesures** : banc des lueurs sur puce Apple : non mesuré, GitHub n'avait pas de machine ; Mac Intel +9 % sur le mélange seul, à confirmer.
