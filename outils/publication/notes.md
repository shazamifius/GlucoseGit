**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Linux et Android.

**Ce qui change depuis la 2.0.4-beta.34** — une IA d'internet n'entre plus que dans les documents que vous lui avez nommés, un texte en cours de frappe ne se perd plus, un canevas partagé qu'on rouvre revient dans sa salle, les canevas partagés résistent mieux, ce qu'un texte a écarté revient quand il s'en va, et les fichiers qu'on dépose ne se posent plus les uns sur les autres.

**Ce qu'un texte écarte revient**

* **Un texte qui grandit écarte ses voisins ; déplacez-le ou supprimez-le, ils reviennent** d'où ils étaient, et la membrane qui avait grandi reprend sa taille. Même après avoir fermé et rouvert Glucose. Avant, le trou restait.
* **Raccourcir un texte** les fait revenir d'autant : par son bord, ou en effaçant des lignes, même un autre jour. Une hauteur que vous avez tirée à la main reste. Un texte collé, ou tapé sur un autre appareil, garde sa hauteur : tirez son bord.
* **Ce que vous avez déplacé vous-même entre-temps ne bouge pas**, et rien ne revient sur une place prise depuis.
* **Tirer une flèche entre un nœud d'une membrane et un nœud qui touche son bord fait entrer celui-ci** dans la membrane. Une flèche posée par une IA ne range rien.
* **Un seul `Ctrl+Z`** défait le geste et ce qui a bougé avec lui.

**Des canevas partagés plus solides**

* **Quelqu'un qui a le code et voudrait nuire a moins de prise** : il ne peut plus empêcher ce qu'un autre écrit d'arriver. Mettez à jour tous les appareils du partage.
* **« Rejoindre… » passe devant quand cet appareil connaît déjà ce partage.** Avant, une touche `Entrée` pouvait ouvrir une seconde salle, et deux appareils se croyaient ensemble.
* **Une photo rangée dans un dossier par l'un, pendant qu'un autre la remet sur le tableau,** n'existe plus en double.
* **Un canevas partagé plein le dit**, une fois, et garde votre travail sur votre appareil.
* **Une note posée à la place d'une autre qu'on vient de retirer** reste, chez tout le monde.
* **Un texte écrit par une IA d'internet garde sa marque** quand vous le collez dans un autre document : une autre IA ne le prend plus pour vos mots. Dans un canevas partagé, cette marque ne se voit encore que chez vous.

**Déposer, coller, partager**

* **Ce que vous déposez ne recouvre plus rien.** Le premier fichier se pose sous votre doigt ou votre souris, les suivants à côté. Si la place est prise, ils vont à la plus proche, et la vue vous les montre. Avant, ils tombaient en cascade, l'un sur l'autre et sur vos nœuds.
* **Lâchés dans une membrane, ils sont dedans** : elle grandit et écarte ses voisins ; une membrane minimisée garde sa taille.
* **Un texte plus long qu'une page naît haut d'une page, et se lit en défilant.** Il est là en entier ; tirez son bord pour en voir plus. Vos textes d'avant ne changent pas de taille.
* **Un seul `Ctrl+Z`** défait tout le dépôt.

**Sélectionner**

* **Le cadre de sélection prend une flèche quand il touche son trait.** Avant, il prenait aussi celles qui passaient loin de lui, en diagonale.
* **Plusieurs nœuds choisis n'ont plus qu'un cadre.** Une copie réduite pouvait se dessiner à côté d'eux, dans une membrane minimisée.

**Et aussi**

* **Au téléphone ou à la tablette avec un clavier branché, `Entrée` ne vide plus un champ déjà rempli** : le nom proposé dans « Collaborer », la date d'un nœud, une case de storyboard.
* **Le journal technique, si vous l'avez accepté, dit aussi la version du pilote de votre carte graphique** : des nombres, pour comprendre les défauts d'affichage. [TELEMETRIE.md](https://github.com/shazamifius/GlucoseGit/blob/main/TELEMETRIE.md) dit tout ce qu'il envoie.
* **Un document abîmé par une coupure de courant s'ouvre sans attendre**, quand sa fin n'est plus que des zéros.
* **Un nœud qu'une IA sort d'une membrane minimisée va où elle l'a dit.**
* **Une IA qui déplace une flèche entre deux nœuds d'une membrane minimisée ne fige plus Glucose.** La flèche suit ses nœuds, et l'IA l'apprend.
* **Sur un appareil lent, un nœud écarté ou une membrane minimisée ne restent plus affichés où ils étaient** jusqu'au geste suivant.
* **Une IA qui redit à une membrane sa propre place ne la déplace plus.** Avant, une très grande membrane pouvait descendre, loin, avec tout ce qu'elle contient.
* **Toucher un message le ferme**, sans choisir le nœud qui est dessous.
* **Ranger une note dans un dossier, puis annuler, ne déplace plus ses voisines**, dans un canevas partagé.
* **Supprimer une membrane minimisée ne fait plus sauter ce qu'elle contenait** : ses nœuds restent où vous les voyiez, à leur vraie taille, et leurs voisins s'écartent.

**Sur un Mac, pour qui compile Glucose lui-même** (aucune version pour Mac n'est encore à télécharger)

* **`Cmd` commande** : `Cmd+Z` annule, `Cmd+C` copie, et les menus disent `Cmd` et `Option`. Avant, Glucose ne lisait cette touche nulle part.
* **`Option` écrit** les signes qui en ont besoin (`{`, `[`, `|`, `~`), et **`Ctrl` avec un clic ouvre le menu**.
* **Personne ne l'a encore essayé sur un vrai Mac**, seulement par des épreuves. Trois gestes nous aideraient, à raconter [ici](https://github.com/shazamifius/GlucoseGit/issues) : déplacez une note puis `Cmd+Z`, elle doit revenir ; dans une note, tapez une accolade avec `Option`, elle doit s'écrire ; tenez `Ctrl` et cliquez sur une note, son menu doit s'ouvrir.

**Une IA d'internet, un seul document**

* **« Tout le document… » vaut pour le document que la question nomme, et pour aucun autre.** Avant, l'accès donné devant un document suivait tous ceux que vous ouvriez ensuite.
* **Vous ouvrez un autre document et l'IA y frappe** : Glucose vous le demande, une fois, avec le nom de celui-là. « Refuser » tient pour ce document jusqu'à ce que Glucose se ferme.
* **« Tous mes documents » se choisit à part**, et dit ce que cela veut dire : y compris ceux que vous ouvrirez plus tard. Ce choix n'est jamais coché d'avance.
* **La liste des IA dit où chacune entre.** « Retirer » peut reprendre un seul document et lui laisser les autres.
* **L'accès suit le document renommé ou déplacé sur le même disque.** Une copie, elle, n'en hérite pas. Sur un Mac, une vieille sauvegarde remise à la place du document fait reposer la question.

**Un texte tapé ne se perd plus**

* **Poser un nœud pendant qu'on écrit dans un autre garde ce qu'on écrivait.** Avant, au téléphone, quand un long texte passait sous la languette de la barre de côté, prendre l'outil Texte puis toucher le canevas effaçait sans un mot tout ce qui venait d'être tapé. `Ctrl+Z` défait maintenant l'un, puis l'autre.
* **Toucher la languette de la barre de côté** ne choisit plus le nœud qui passe dessous.

**Un canevas partagé rouvert revient dans sa salle**

* **Quitter un canevas partagé pour un autre document, puis le rouvrir, vous ramène avec les autres.** Avant, il fallait fermer et relancer Glucose : d'ici là, ce que vous écriviez n'arrivait à personne, et rien ne le disait. Rien ne se perdait, tout partait à la relance.
* **S'il ne peut pas y revenir, Glucose le dit tant que cela dure** : « hors du partage », en rouge, à côté des onglets. Ce que vous écrivez alors reste chez vous ; « Collaborer » vous y ramène.

**Vous aviez déjà donné « Tout le document… » à une IA ?** Glucose vous reposera la question, une fois par document : l'accord d'avant ne disait pas pour lequel il valait. D'ici votre réponse, l'IA n'y entre pas. Un accès donné à une membrane ne change pas.

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci. Une version d'avant la beta.13 ne les ouvre pas, et dans un canevas partagé, elle ne voit pas les textes neufs.

* **Vous venez de la beta.33 ou d'avant ?** Le nom de vos photos partait avec elles dans un canevas partagé : il reste chez vous depuis la [2.0.4-beta.34](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.34), dont la page dit tout ce qu'elle a changé.
* **Vous venez de la beta.32 ou d'avant ?** Glucose pouvait se fermer d'un coup pendant qu'une IA rangeait vos nœuds : c'est réparé depuis la [2.0.4-beta.33](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.33), dont la page dit tout ce qu'elle a changé.
* **Vous venez d'une version d'avant la beta.32 ?** La [2.0.4-beta.32](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.32) a réparé plusieurs défauts de sécurité et des textes qui pouvaient se perdre ; sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.27 ou d'avant ?** Un document privé pouvait entrer dans un canevas partagé : c'est réparé depuis la [2.0.4-beta.28](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.28), dont la page dit tout ce qu'elle a changé.
* **Vous venez de la beta.24 ou d'avant, au téléphone ou à la tablette ?** Un très long texte (plus de 60 000 lettres environ) pouvait s'effacer quand on l'ouvrait pour l'écrire ; c'est réparé depuis la [2.0.4-beta.25](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.25), dont la page dit comment retrouver le vôtre.
* **De la beta.19 ou d'avant ?** Une faille de sécurité des canevas partagés est corrigée depuis la [2.0.4-beta.20](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.20). Glucose vous demandera, une seule fois, de poser à nouveau vos dossiers du disque et vos vidéos gardées à côté ; la page de la beta.20 dit le détail.
* **De la beta.13 ou d'avant ?** Une fenêtre de l'ancienne version et une de la nouvelle ne se préviennent pas quand elles ouvrent le même document.
* **De la beta.7 ou d'avant ?** Le serveur de partage a changé à la beta.8. Un élément retiré sur une machine peut revenir d'une autre, et un élément différent des deux côtés est gardé en double.

{defauts}
