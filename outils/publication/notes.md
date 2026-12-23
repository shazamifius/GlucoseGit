**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, macOS, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.24** — partager un texte vers Glucose depuis le téléphone, importer un canevas d'Obsidian, glisser un fichier depuis VS Code. **Au téléphone et à la tablette, mettez à jour : un très long texte pouvait s'y effacer** (le détail et comment le retrouver sont plus bas).

**Ce que vous pouvez faire de plus**

* **Au téléphone, partager un texte vers Glucose** : une phrase choisie dans une page se pose avec l'adresse de sa page. Les images et les liens se partageaient déjà.
* **Au téléphone, garder ses documents ailleurs que dans Glucose.** Android les efface si vous désinstallez l'application : « Garder mes documents hors de Glucose… », dans les réglages, en envoie une copie où vous voulez.
* **Importer un canevas d'Obsidian** (un fichier `.canvas`) : il s'ouvre dans un onglet neuf, et un seul `Ctrl+Z` le retire. Glucose dit ce qu'il n'a pas pu reprendre.
* **Glisser un fichier depuis VS Code**, sous Linux et sous Windows : il se pose en script, sous son vrai chemin. Sous Windows, VS Code n'en donne qu'un à la fois.
* **Garder dans le document les photos d'un dossier du disque** : clic droit sur le dossier, « Garder ses photos dans le document ». Elles voyagent alors avec lui.
* **Choisir tout ce qui est relié** : clic droit sur un nœud ou une flèche, et tout ce que les flèches relient, de proche en proche, est choisi.
* **Voir les émojis composés entiers** : une famille (👨‍👩‍👧), un drapeau, une couleur de peau.
* **Couper ce qui sort de Glucose, pour une organisation** (mises à jour, partage, IA, images du web…), sur tout un poste, sans que l'utilisateur puisse le rallumer : [le mode d'emploi](https://github.com/shazamifius/GlucoseGit/blob/main/INSTITUTION.md).

**Ce qui va mieux**

* **Sans carte graphique, Glucose est plus fluide** : il dessine lui-même, au lieu de passer par une carte que le système imite.
* **Écrire un texte sous Linux ne vide plus la batterie** : un cœur du processeur tournait sans arrêt, sans rien faire.
* **Le grand titre d'une membrane, vu de près, est dessiné par la carte graphique**, au téléphone aussi. Dites-nous si vous sentez une différence en zoomant.

**Ce qui est réparé**

* **Au téléphone et à la tablette, un très long texte pouvait s'effacer.** Dans toutes les versions Android jusqu'à la beta.24, toucher deux fois un texte de plus de 65 535 octets (environ 60 000 lettres) pour l'écrire pouvait le vider, ou n'y laisser entrer aucune lettre. Un texte plus court n'a jamais été touché, l'ordinateur non plus.
  **Si cela vous est arrivé, votre texte est encore dans le document** : appui long sur le fond, « Palette de commandes… », « Time Machine », puis la réglette, un peu avant la fin ; quand le texte réapparaît, « Restaurer cet état ». Juste après l'accident, « Annuler » suffit.
* **Au téléphone**, le clavier sort pour chaque champ, Entrée le valide, un nom trop long reste dans son champ, et un très long texte se copie.
* **Sous Windows**, une mise à jour ne peut plus attendre sans fin : elle dit quel programme tient Glucose ouvert, et « Annuler » garde la version d'avant.
* **Coller ou importer un domaine dont le nom est déjà pris** : Glucose demande si c'est le même sujet.
* **Une photo sortie d'un dossier du disque, puis retouchée**, se montre à jour partout.
* **Une membrane garde sa taille à la réouverture**, au lieu de revenir parfois trop courte.
* **Une photo tournée ou agrandie tout au bord du monde** y reste entière.
* **Changer de nom, puis `Ctrl+Z`**, ne rend plus l'ancien nom à vos rideaux.
* **Sous Windows, un lien glissé de Firefox** ne pose plus une deuxième tuile, « Zone.Identifier ».

**À essayer, si vous le pouvez** : au téléphone, partager une phrase depuis votre navigateur vers Glucose.

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** Un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne, et dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs.

* **Vous venez de la beta.19 ou d'avant ?** Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20). Glucose vous demandera, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.
* **De la beta.13 ou d'avant ?** Une fenêtre de l'ancienne version et une de la nouvelle ne se préviennent pas quand elles ouvrent le même document.
* **De la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8. Un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis ; sur les très grandes cartes, le zoom a encore des à-coups ; au téléphone, zoomer peut ralentir par moments, et la vitesse d'écriture au milieu d'un très long texte n'a pas encore été mesurée sur un vrai appareil.
