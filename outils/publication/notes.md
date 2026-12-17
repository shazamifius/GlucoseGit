**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.13** — une version de sécurité et de réparations.

* **Sécurité, sous Windows** : un lien piégé dans un document reçu pouvait lancer un programme sur votre ordinateur quand vous le suiviez (Ctrl+clic). C'est corrigé : un lien n'ouvre plus qu'une page web (http, https) ou un courriel (mailto), et Glucose dit quand il en refuse un. Si vous ouvrez des documents venus d'autres personnes, mettez à jour.
* **Sécurité, sous Linux** : la mise à jour d'un paquet `.deb` ou `.rpm` est désormais vérifiée par l'administrateur au moment même où il l'installe ; la fenêtre du mot de passe nomme Glucose au lieu de `dpkg`. Cela ne servira qu'à la mise à jour **suivante** : celle-ci s'installe encore à l'ancienne, par la version que vous avez. Et ce chemin n'a été essayé que sur les machines d'essai de GitHub, pas encore sur un vrai bureau.
* **Un ancien document de Glucose Tauri** forgé pour remplir la mémoire ne peut plus faire tomber Glucose : son ouverture s'arrête et le dit.
* **Une photo PNG en 16 bits dont l'en-tête annonce une taille démesurée** (un fichier abîmé, ou forgé exprès) **fermait Glucose**, et le refermait à chaque ouverture du document qui la contenait. Elle est désormais refusée, et Glucose reste ouvert ; les vraies photos en 16 bits s'affichent comme avant, aux mêmes couleurs.
* **Une image forgée pour réclamer plus de mémoire que l'appareil n'en a** n'est plus décodée : elle est refusée avant d'avoir rien demandé. Sous Windows et sur téléphone, elle pouvait fermer Glucose.
* **Le journal technique** (seulement si vous avez accepté de l'envoyer) : répondre « non » efface bien ce qui est parti, même sans réseau — Glucose redemande l'effacement à chaque lancement jusqu'à ce que le serveur réponde ; et une erreur interne n'envoie plus aucun chemin de l'ordinateur où Glucose a été compilé. le serveur efface de lui-même tout ce qu'il a reçu au bout de 90 jours. `TELEMETRIE.md` dit exactement ce qui part.
* **Deux fenêtres, un document** : ouvrir un document qu'une autre fenêtre de Glucose tient déjà la fait clignoter tout de suite, au lieu d'une demi-seconde plus tard, et sans la réveiller deux fois par seconde le reste du temps (aussi sous Windows).
* **Coller** : un presse-papiers qui échoue le dit au lieu de se taire ; une image illisible n'empêche plus de coller le texte qui l'accompagne.
* **Une membrane réduite** : survoler la pastille d'une flèche qui y entre l'éclaire, comme sur le tableau.
* **Le GUIDE et le README** disent ce qui existe vraiment (le travail à plusieurs, les plugins, les rideaux), et nomment le mode référence.

**À essayer, si vous le pouvez** : sous Windows, un Ctrl+clic sur un lien d'un texte (une page s'ouvre) ; deux fenêtres sur le même document. Sous Linux, en paquet `.deb` ou `.rpm` : la prochaine mise à jour, et ce que dit la fenêtre du mot de passe.

**Une fenêtre d'avant la bêta 14 et une d'après ne se préviennent pas** quand elles ouvrent le même document : mettez à jour toutes vos machines.

**Mettez à jour toutes vos machines, téléphone compris** : un document où cette version a écrit ne s'ouvre plus dans une version plus ancienne. Dans un canevas partagé, un appareil pas à jour ne voit pas les textes neufs : mettez-le à jour.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups ; en tapant vite entre des nœuds voisins, une lettre peut faire sauter ses voisins d’un cran ; une photo tournée n'est pas encore bornée par un mur, et un texte qu'on écrit contre un mur le recouvre. Juste après un changement de nom, un Ctrl+Z rend l'ancien nom à la bande d'un rideau, et un second changement de nom ne la rattrape plus.
