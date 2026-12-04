**Glucose {version}** — Glucose, réécrit en Rust.

**Changement de serveur de partage — à lire si vous partagez un canevas.** Glucose parle désormais à un nouveau serveur de partage (celui des versions d'avant est resté en vie, mais la beta.7 et celle-ci ne se voient plus : **mettez à jour toutes vos machines, téléphone compris**, ou elles ne seront plus dans la même salle). Un canevas déjà partagé se retrouve : la première machine qui revient redonne son canevas à la salle vide du nouveau serveur, les autres le reçoivent, sans rien effacer : ce qu'une machine restée en arrière avait d'autre s'ajoute, et un élément différent des deux côtés est gardé en double. Si l'une d'elles attend « Relié ; le canevas arrive… », « Quitter le partage », puis partagez de nouveau et redonnez le code.

**Ce qui change depuis la 2.0.4-beta.7**

* **Les formules au milieu d'une phrase** : `$…$` se dessine dans la phrase (aussi dans un tableau, un titre et à l'export) ; une formule fausse montre sa source en rouge ; un prix (« 5 $ et 6 $ ») n'est plus lu comme une formule.
* **Collaborer** : la fenêtre ouverte se met à jour quand l'état du partage change (« Il se relie… » → « Relié ») sans la rouvrir.
* **La porte pour les IA** (Claude.ai et les autres) parle au même serveur que Glucose, sur le PC comme sur le téléphone.
* **Les vidéos** : une vidéo demandée depuis deux onglets entre bien dans le document dans les deux ; un morceau partiel ou trop long ne bloque plus.
* **Le minuteur** : l'arc de progression paraît au bon endroit.
* **La barre du temps et la frise** : une date démesurée (« 1e400 Ma », une année au bout du monde) est refusée au lieu de devenir une date au hasard ; plus de plantage en tapant la plus petite année possible.
* **Les flèches** : une flèche vers la membrane qui contient son nœud ne la retraverse plus.
* **La solidité** : un document ou un message d'un autre appareil abîmé ou aux nombres démesurés est refusé sans jamais faire planter ; des épreuves exhaustives (tous les bits d'un fichier, des millions de textes) gardent la mise en page, les sélections et l'histoire.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; après ce changement de serveur, un élément retiré sur une machine peut revenir d'une autre ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups.
