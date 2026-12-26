**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.38** — Glucose ne se fige plus quand un nœud qu'un texte avait poussé revient à sa place, ni quand on revient dans un canevas partagé après une longue coupure ; une IA ne peut plus le figer en déplaçant une flèche, ni faire descendre une grande membrane ; un autre moteur de dessin s'essaie quand l'écran montre des taches ; Glucose lit les touches d'un Mac.

**Un gel, réparé**

* **Emporter ou retirer un texte pouvait figer Glucose** (beta.37 et beta.38) : un nœud que ce texte avait poussé revient alors à sa place, et il restait parfois pris entre une autre note et le titre d'une grande membrane. Il fallait fermer Glucose de force. Votre travail revenait en le rouvrant, sauf ce dernier geste. Maintenant, un nœud sans place où revenir reste où il est.

**Les canevas partagés**

* **Revenir après une longue coupure ne fige plus l'écran**, même si vous avez beaucoup travaillé pendant ce temps, et les autres aussi.
* **Deux appareils qui glissent la même photo ou la même note en même temps** finissent avec elle exactement au même endroit.

**Les membranes minimisées**

* **Entré dans une membrane minimisée, vous pouvez la supprimer sans que rien ne saute** : ses nœuds restent où vous les voyez, et vous vous retrouvez dans celle qui la portait. `Ctrl+Z` la rend, et vous y êtes de nouveau.
* **Une membrane minimisée que vous glissez garde son contenu dedans tout le long** : il restait en arrière sous votre main, et ne la rejoignait qu'au moment de la lâcher.

**Quand une IA range**

* **Une IA qui déplaçait une flèche entre deux nœuds d'une membrane minimisée pouvait figer Glucose** : c'est réparé. Seule la beta.38 avait ce défaut. La flèche suit ses nœuds, et l'IA l'apprend.
* **Une IA qui redit à une membrane sa propre place ne la déplace plus.** Avant, une très grande membrane pouvait descendre, loin, avec tout ce qu'elle contient.

**Sur un appareil lent**

* **Un nœud écarté ou une membrane minimisée ne restent plus affichés où ils étaient** jusqu'au geste suivant.

**Des blocs de couleur ou des taches à l'écran ?**

* **Un autre moteur de dessin s'essaie** : « Réglages », puis « Dessiner par OpenGL ». Si c'est mieux, « Garder OpenGL ». Sinon, « Dessiner comme avant », ou fermez et rouvrez Glucose : un essai que vous n'avez pas gardé s'oublie. Le bouton n'est là que si votre appareil a les deux. Si Glucose répond que cet appareil ne sait pas, écrivez-le-nous [ici](https://github.com/shazamifius/GlucoseGit/issues) : c'est aussi une réponse.

**Le journal technique, si vous l'avez accepté**

* **Il dit maintenant quand votre travail a été en danger**, sans un mot de vos textes : une saisie que le document n'a pas gardée, un canevas partagé qui ne retrouve pas sa salle, deux personnes qui n'y voient pas la même chose.
* **Une mise à jour au téléphone n'y passe plus pour une panne.**
* **Pour l'éteindre** : clic droit sur le canevas (ou deux touchers sur le vide), « Journal technique… », puis « Non ». Ce qui était parti s'efface. [TELEMETRIE.md](https://github.com/shazamifius/GlucoseGit/blob/main/TELEMETRIE.md) dit tout ce qu'il envoie.

**Sur un Mac, pour qui compile Glucose lui-même** (aucune version pour Mac n'est encore à télécharger)

* **`Cmd` commande** : `Cmd+Z` annule, `Cmd+C` copie, et les menus disent `Cmd` et `Option`. Avant, Glucose ne lisait cette touche nulle part.
* **`Option` écrit** les signes qui en ont besoin (`{`, `[`, `|`, `~`), et **`Ctrl` avec un clic ouvre le menu**.
* **Personne ne l'a encore essayé sur un vrai Mac**, seulement par des épreuves. Trois gestes nous aideraient, à raconter [ici](https://github.com/shazamifius/GlucoseGit/issues) : déplacez une note puis `Cmd+Z`, elle doit revenir ; dans une note, tapez une accolade avec `Option`, elle doit s'écrire ; tenez `Ctrl` et cliquez sur une note, son menu doit s'ouvrir.

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci. Une version d'avant la beta.13 ne les ouvre pas, et dans un canevas partagé, elle ne voit pas les textes neufs.

* **Vous venez de la beta.37 ou d'avant ?** La [2.0.4-beta.38](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.38) a réparé un texte en cours de frappe qui pouvait se perdre et un canevas partagé rouvert qui restait hors de sa salle, et rendu les canevas partagés plus solides : mettez à jour tous les appareils du partage. Si vous aviez donné « Tout le document… » à une IA, Glucose vous reposera la question, une fois par document. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.33 ou d'avant ?** Le nom de vos photos partait avec elles dans un canevas partagé : il reste chez vous depuis la [2.0.4-beta.34](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.34), dont la page dit tout ce qu'elle a changé.
* **Vous venez de la beta.32 ou d'avant ?** Glucose pouvait se fermer d'un coup pendant qu'une IA rangeait vos nœuds : c'est réparé depuis la [2.0.4-beta.33](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.33), dont la page dit tout ce qu'elle a changé.
* **Vous venez d'une version d'avant la beta.32 ?** La [2.0.4-beta.32](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.32) a réparé plusieurs défauts de sécurité et des textes qui pouvaient se perdre ; sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.27 ou d'avant ?** Un document privé pouvait entrer dans un canevas partagé : c'est réparé depuis la [2.0.4-beta.28](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.28), dont la page dit tout ce qu'elle a changé.
* **Vous venez de la beta.24 ou d'avant, au téléphone ou à la tablette ?** Un très long texte (plus de 60 000 lettres environ) pouvait s'effacer quand on l'ouvrait pour l'écrire ; c'est réparé depuis la [2.0.4-beta.25](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.25), dont la page dit comment retrouver le vôtre.
* **De la beta.19 ou d'avant ?** Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20). Glucose vous demandera, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.
* **De la beta.13 ou d'avant ?** Une fenêtre de l'ancienne version et une de la nouvelle ne se préviennent pas quand elles ouvrent le même document.
* **De la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8. Un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

{defauts}
