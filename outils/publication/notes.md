**Glucose {version}** — Glucose, réécrit en Rust.

**Ce qui change depuis la 2.0.4-beta.8**

* **Collaborer, qui commande** : un code administrateur ; dans une salle administrée, lui seul change ou limite les codes, et l'IA d'un invité lui demande son accord.
* **Qui est entré** : voir les appareils venus dans un canevas partagé et fermer la porte à un seul.
* **Les accès à ce document** : une seule page pour le partage, les IA de la porte (retrait une à une) et les programmes de cette machine.
* **Changer les codes** ferme vraiment l'ancienne salle ; la présence des autres reste juste même quand personne ne bouge.
* **Plugins** : installer des presets posés sur GitHub, montrés avant d'être écrits ; liste, mise à jour, retrait.
* **Réglages** : un clic sur le mot GLUCOSE (ou « Réglages… » dans la palette) ; la recherche de mises à jour se coupe, et `GLUCOSE_SANS_MISE_A_JOUR=1` la coupe pour un parc entier.
* **Copie de secours en `.md`** : à la demande, tout le texte en fichiers lisibles sans Glucose.
* **Les vidéos reçues** sont vérifiées par l'empreinte de leur contenu.
* **La sécurité** : trois failles connues de dépendances corrigées ; le code est analysé en continu ; chaque fichier de cette version porte une preuve de provenance (`gh attestation verify <fichier> --repo shazamifius/GlucoseGit`) et la liste de ses composants.

**Vous venez de la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8 : mettez à jour toutes vos machines, téléphone compris. Après ce changement, un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

**Encore connu** : dans un canevas partagé, une photo dont personne de connecté n'a les octets reste grise jusqu'au retour de quelqu'un qui les a ; la Time Machine d'un appareil qui a rejoint un canevas ne montre que les gestes faits depuis qu'il l'a rejoint ; une famille d'émojis (👨‍👩‍👧) s'affiche en personnes côte à côte ; sur les très grandes cartes, le zoom a encore des à-coups.
