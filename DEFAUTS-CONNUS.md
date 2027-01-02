# Défauts connus

Ce qui ne marche pas encore comme il faut dans Glucose, et quoi faire en attendant. **D'abord ce qui peut perdre
un texte, ou le montrer à quelqu'un.**

Cette page suit le code : un défaut en sort quand sa réparation y entre. Votre version peut être plus ancienne :
ses notes, dans les [Releases](https://github.com/shazamifius/GlucoseGit/releases), mènent à la page de ce jour-là, depuis que cette page existe.

## Avant d'installer : dix gestes

1. **Mettez tous vos appareils à jour ensemble**, et fermez un document sur l'un avant de l'ouvrir sur l'autre.
2. **Si Glucose affiche « pas enregistré », agissez avant de le fermer** : libérez de la place, ou enregistrez sous un autre nom.
3. **Au téléphone, installez une version neuve par-dessus l'ancienne.** Désinstaller efface vos documents : avant, la flèche au
   bord gauche, puis « Réglages » (dans l'interface neuve : le nom du document, puis « Réglages »), puis « Garder mes documents hors
   de Glucose… ».
4. **Pour donner un document, choisissez d'abord ce que vous donnez, puis donnez une image** (`Ctrl+E`, un nom en `.png`), ou
   copiez-le dans un document neuf (`Ctrl+N`) : le fichier `.glucose` garde ce que vous avez effacé. Sans choix, l'image porte
   tout le tableau que vous regardez.
5. **Dans un document partagé, n'ouvrez que ce que vous acceptez de donner pour de bon** : refermer un rideau n'efface pas ce que les
   autres ont pu garder.
6. **Ne donnez le code « écrire » qu'à des gens de confiance.** Le code « lire » suffit pour regarder.
7. **Pas de nom privé pour un domaine** : son nom part chez ceux avec qui vous partagez.
8. **Avec un lecteur d'écran, ou en arabe, hébreu, chinois, japonais et coréen**, prévoyez une autre application à côté :
   un lecteur d'écran ne lit rien dans Glucose, et ces écritures ne s'y affichent pas. Vos textes, eux, restent entiers.
9. **Sur un réseau d'entreprise qui inspecte le chiffrement**, lisez d'abord la page [Pour une institution](INSTITUTION.md).
10. **Sur un Mac, gardez une copie de vos documents importants** : il y est peu éprouvé à la main.

Chacun s'explique plus bas, avec le reste.

## Ce qui peut perdre un texte, ou le montrer

- **Ce que vous êtes en train d'écrire peut se perdre, dans deux cas.** Dans un document partagé, si Glucose s'arrête net (un
  plantage, une coupure de courant, Android qui le ferme) après qu'un autre a changé quelque chose pendant que vous écriviez. Et
  dans la Time Machine, si vous cliquez « Restaurer » sur un moment d'avant le bloc où vous écrivez encore.
  *En attendant* : quand vous avez fini d'écrire, et toujours avant « Restaurer », touchez à côté du bloc. Vos mots sont
  alors dans le document.
- **Sous Android 10 et avant, Glucose ne s'ouvre pas.** De la bêta 13 à la bêta 58, il demande au téléphone une fonction
  qu'Android n'a que depuis la version 11.
  *En attendant* : n'installez pas cette version, elle ne s'ouvrira pas. Ne désinstallez rien : vos documents sont là, la prochaine
  les rouvrira.
- **Dupliquer une membrane qui a un rideau (`Ctrl+D`) ne duplique pas son rideau.** Les deux membranes montrent le même : effacer
  ce qu'il porte dans la copie l'efface aussi dans l'original.
  *En attendant* : copiez et collez la membrane (`Ctrl+C`, `Ctrl+V`). Si c'est arrivé, `Ctrl+Z` le rend.
- **Supprimer une membrane supprime aussi son rideau et tout ce qui y est écrit, sans le dire.** Ce qui est posé dans la membrane
  elle-même reste. *En attendant* : si son rideau porte quelque chose, sortez-le d'abord. Si c'est arrivé, `Ctrl+Z` rend tout.
- **L'IA du tiroir (Gemini) peut lire vos rideaux, même jamais ouverts aux autres.** Ce qu'elle lit part chez Google.
  *En attendant* : ne lui parlez pas dans un document dont un rideau porte un secret.
- **Dans un document partagé, `Ctrl+Z` peut retirer les mots d'un autre.** S'il a écrit dans le bloc que vous veniez de changer,
  annuler votre changement emporte aussi le sien. Ses mots restent dans la Time Machine (`Ctrl+H`).
  *En attendant* : si un autre y a écrit après vous, corrigez à la main au lieu d'annuler.
- **« Limiter le lien », sans réseau, dit que c'est fait alors que ça ne l'est pas.** Si vous fermez Glucose avant que le réseau
  revienne, le lien reste ouvert à ceux qui l'ont.
  *En attendant* : limitez-le quand Glucose est relié. Si vous l'avez fait sans réseau, refaites-le une fois relié.
- **Un document partagé que vous déplacez hors de Glucose sort du partage sans le dire.** « Partager » affiche alors que
  personne d'autre ne le voit : ceux à qui vous l'aviez partagé en gardent pourtant leur exemplaire, et le partage continue sans
  vous. Ce que vous écrivez ensuite ne leur arrive plus.
  *En attendant* : laissez un document partagé là où il est. Pour arrêter de le partager, faites-le dans « Partager » avant.
- **Sur un ordinateur, le code pour écrire peut être copié à la place de celui pour regarder.** Dans « Partager », les lignes
  descendent quand quelqu'un arrive, juste sous la souris.
  *En attendant* : relisez la ligne que vous venez de copier avant de l'envoyer.
- **Au téléphone, trois gestes peuvent effacer sans qu'on l'ait voulu.** Glisser en partant de « Supprimer » ou de « Jeter ce
  document » agit dès que le doigt se pose. Toucher à deux doigts juste après avoir écrit peut défaire tout le texte. Et un bloc
  choisi juste après une case de storyboard : « Supprimer » retire la case, et sa description.
  *En attendant* : touchez à côté du bloc après avoir écrit, et faites glisser la page depuis le vide. Si c'est arrivé, « Annuler »
  ou « Rétablir » le rend tout de suite ; un document jeté se reprend parmi les documents jetés.
- **Au téléphone, désinstaller Glucose efface vos documents.** Ils vivent dans l'application, et Android les retire
  avec elle.
  *En attendant* : installez une version neuve par-dessus l'ancienne. Avant de désinstaller : la flèche au bord
  gauche, puis « Réglages » (dans l'interface neuve : le nom du document, puis « Réglages »), puis « Garder mes documents hors de
  Glucose… ».
- **Un texte effacé reste dans le fichier.** L'histoire du document le garde, pour `Ctrl+Z` et la Time Machine. Qui
  reçoit votre fichier `.glucose` peut donc relire ce que vous aviez effacé.
  *En attendant* : donnez une image (`Ctrl+E`, un nom en `.png`), ou copiez ce que vous voulez donner dans un document neuf
  (`Ctrl+N`).
- **Un rideau que vous avez ouvert aux autres, puis repris, a pu être gardé.** Qui l'a vu le garde dans son passé, et qui
  rejoint le partage plus tard, avec les mêmes codes, peut techniquement le relire.
  *En attendant* : n'ouvrez que ce que vous voulez vraiment donner. Pour les prochains venus, `Changer les codes`, dans
  Collaborer, repart sans lui, dans une salle neuve. Si vous n'administrez pas ce partage, l'ancienne reste ouverte à ses codes :
  qui les a peut encore l'y relire.
- **Un document ouvert, qu'un autre programme remplace ou efface, n'a plus de fichier à lui.** Sous Linux et macOS :
  un outil de synchronisation (Syncthing, Nextcloud…) pose sa version par-dessus le fichier ouvert, ou quelqu'un
  l'efface. Glucose le voit au geste suivant, affiche « pas enregistré », et propose de garder votre version ailleurs.
  S'il est arrêté net avant (un plantage, une coupure de courant, l'ordinateur qu'on éteint), ce que vous aviez écrit
  n'est plus nulle part. Mis à la corbeille, le fichier vit encore : Glucose le dit et propose de le remettre à sa place.
  Vider la corbeille avant le perd.
  *En attendant* : dès que Glucose l'affiche, enregistrez sous un autre nom. Et fermez le document sur un appareil
  avant de l'ouvrir sur l'autre.
- **Disque plein, ce que vous écrivez peut n'être gardé qu'en mémoire.** Glucose affiche « pas enregistré » et
  réessaie tout seul. Si ses propres fichiers sont sur ce même disque, comme toujours au téléphone, fermer Glucose
  avant qu'il ait réussi perd ce qui attend.
  *En attendant* : libérez de la place d'abord. Sinon, copiez vos derniers textes dans une autre application.
- **À deux sur le même texte sans se voir, une version peut encore quitter l'écran.** Dans un document partagé, les deux
  restent d'habitude, l'une à côté de l'autre. Mais rien ne se pose à côté si l'appareil dont le texte garde la place a une
  version d'avant de Glucose, ou s'il s'arrête net à cet instant. De même pour le titre d'une membrane, le mot d'une flèche ou
  une case de storyboard. *En attendant* : la version recouverte est dans la Time Machine (`Ctrl+H`).
- **La copie d'un texte récrit à deux peut manquer si l'un de vous le supprime, puis le rend par `Ctrl+Z`.** Dans un document
  partagé, ce texte ou son onglet, au moment où l'autre l'écrit. *En attendant* : la version recouverte est dans la Time
  Machine (`Ctrl+H`).
- **Une photo collée peut manquer si Glucose s'arrête net juste après.** Son bloc reste et le dit ; tout ce que vous avez écrit
  ensuite est là. Partagée depuis une autre application au téléphone, elle est gardée dès que Glucose l'a lue, sauf disque
  plein. *En attendant* : collez-la de nouveau.
- **Un onglet supprimé pendant qu'une autre personne y écrit emporte ses mots.** Dans un document partagé, au même moment.
  Glucose lui dit qui l'a supprimé, et l'onglet ne revient pas tout seul. Un texte seul, lui, revient avec ses mots.
  *En attendant* : l'onglet s'ouvre dans sa Time Machine (`Ctrl+H`), tel qu'il était : copiez-y vos mots (`Ctrl+C`).
  « Restaurer » le rendrait à tous, mais déferait aussi tout ce qui s'est fait depuis.
- **À plusieurs, `Ctrl+Z` peut ne pas rendre un texte supprimé si une IA en a posé un neuf sous son nom exact.** Seulement
  une IA branchée sur l'ordinateur d'un des participants, et qui choisit elle-même ce nom.
  *En attendant* : la Time Machine (`Ctrl+H`) montre encore l'ancien, et `Ctrl+C` l'y copie.
- **Un appareil resté sur une version d'avant peut encore effacer un mot.** Dans un document partagé, s'il glisse une case d'un
  storyboard pendant que vous y écrivez, votre mot se perd, chez les deux. Et ce qu'on y écrit dans un texte supprimé au même
  moment par un autre ne revient pas. Ces mots restent dans la Time Machine (`Ctrl+H`) de qui les a tapés.
  *En attendant* : mettez à jour tous les appareils du partage.
- **Le nom de vos domaines part chez ceux avec qui vous partagez un document.** Même celui d'un domaine créé derrière
  votre rideau personnel, le côté d'une membrane que vous seul voyez. Et un domaine que deux de vos documents ont en
  commun, renommé dans l'un, prend ce nom dans l'autre, partagé ou non. Vos textes, eux, restent derrière le rideau.
  *En attendant* : pas de nom privé pour un domaine.
- **Quelqu'un qui a le code « écrire » et un Glucose modifié peut écrire dans votre rideau ouvert.** Ce que Glucose
  envoie n'est pas signé. Un rideau que vous n'avez jamais ouvert, lui, n'est pas parti.
  *En attendant* : ne donnez le code « écrire » qu'à des gens de confiance ; le code « lire » suffit pour regarder.
- **Sur un Mac, copier une photo recadrée emporte la photo entière.** Elle voyage cachée dans la copie, avec tout ce que vous avez
  copié. Collée dans une autre application, rien ne la montre, mais certaines la gardent, et la donnent avec leur document.
  *En attendant* : hors de Glucose, donnez un export (`Ctrl+E`) : il ne porte que ce que le cadre montre.
- **Une flèche copiée seule garde la phrase qu'elle visait.** Celle choisie par « Éditer le texte lié » : la copie ne
  la montre plus, mais la porte encore. Collée dans un document partagé, elle l'emmène chez les autres.
  *En attendant* : retracez la flèche au lieu de la copier.
- **Un dossier du disque, ou une vidéo gardée à côté, dit aux autres où il est chez vous.** Posé dans un document partagé,
  son chemin complet part avec lui, et il contient souvent votre nom de session.
  *En attendant* : avant de partager, clic droit sur le dossier, « Garder ses photos dans le document » ; pour une
  vidéo, choisissez de la mettre dans le document.

## Ce qui gêne, sans rien perdre

- **Une flèche part avec le nœud qu'elle relie, même rangée dans une membrane en « Lire seulement ».** Une IA qui ne peut rien
  toucher dans cette membrane peut retirer, ailleurs, le nœud à l'autre bout. C'est voulu : une flèche ne pointe jamais dans le vide.
  *En attendant* : `Ctrl+Z` rend les deux.
- **Un document écrit par une version récente ne s'ouvre pas dans une plus ancienne.** Glucose le dit, et ne touche pas
  au fichier. Un seul texte dont vous avez choisi le contour, ou éteint le halo, suffit pour les versions
  d'avant la 55.
  *En attendant* : mettez à jour tous vos appareils ensemble.
- **Au retour dans un document partagé très chargé, ce que vous faites repousse l'arrivée des autres.** Glucose rejoue leur travail
  pendant que vous continuez ; un geste de vous, et il recommence. Il lui faut un instant de calme : une seconde après un
  mois très chargé, quatre ou cinq sur un appareil lent. Fermé pendant ce temps, il ne perd rien.
  Tant que vous continuez, les autres ne voient pas ce que vous faites, et Glucose vous le dit.
  *En attendant* : arrêtez-vous le temps que son message disparaisse.
- **Une très grande photo peut s'afficher moins nette.** Quand la mémoire de l'appareil ne la tient pas en entier, Glucose la
  montre en plus petit ; un WebP ou un JPEG « progressif » géant peut ne pas s'afficher du tout, et son cadre le dit.
  *En attendant* : rien n'est perdu, le document la garde entière. Fermez d'autres applications, ou ouvrez-le sur un
  appareil qui a plus de mémoire.
- **Un fichier texte de plus de 100 000 octets n'entre qu'en partie.** Déposé dans Glucose, il est coupé là, et la
  carte le dit sous son titre. Le fichier du disque ne change pas.
  *En attendant* : coupez-le en plusieurs fichiers.
- **Sans carte graphique, zoomer dans un millier de grandes photos avance par à-coups.** Pendant qu'elles se préparent, une
  image peut prendre 30 à 180 millisecondes.
  *En attendant* : répartissez-les sur plusieurs onglets. Avec cent photos, la plus lente prend 17 millisecondes.
- **Dans un document partagé, une photo peut rester grise.** Le serveur ne garde pas les photos : elle vient quand
  quelqu'un qui l'a est connecté.
  *En attendant* : demandez à qui l'a posée d'ouvrir le document.
- **Qui rejoint un document partagé en voit le passé à la mauvaise heure.** Sa Time Machine montre ce qui s'est fait depuis
  le partage, mais tout y porte l'heure de son arrivée.
  *En attendant* : pour savoir quand une chose s'est faite, demandez à quelqu'un qui était là.
- **Dans un document reçu en fichier, le travail de qui l'a envoyé passe pour le vôtre.** Le fichier ne dit pas à qui il
  était. Si vous le partagez ensuite avec cette personne, la Time Machine ne compte pas ce qu'elle avait fait avant de
  l'envoyer quand elle dit ce que « Restaurer » retirerait aux autres. Ce qu'elle fait dans le document partagé, si.
  *En attendant* : pour travailler à plusieurs, donnez le code du partage plutôt que le fichier.
- **Une image posée pendant qu'un autre glisse des cases peut finir dans la case d'à côté.** Dans un document partagé, sur le
  même storyboard ; elle n'est pas perdue.
  *En attendant* : remettez-la dans la sienne.
- **Un rideau personnel qui avait perdu sa membrane peut rester un onglet.** Si vous avez changé de nom dans le partage depuis,
  il ne la retrouve pas à l'ouverture. Vous seul le voyez, et tout ce que vous y avez écrit y est.
  *En attendant* : rangez-le dans un dossier, il s'ouvrira de là.
- **Deux personnes qui changent la liste des champs d'un storyboard au même moment : une seule liste reste.** Dans un document
  partagé. Le champ ajouté par l'autre disparaît, et ce qu'elle y a écrit passe sous le vôtre. Un champ retiré pendant qu'on
  y écrit peut aussi décaler ou effacer le mot de cette case ; il reste dans la Time Machine (`Ctrl+H`) de qui l'a tapé.
  *En attendant* : décidez des champs avant d'écrire à plusieurs, et changez-les un à la fois.
- **« Ranger » cliqué à deux au même moment peut encore éparpiller les blocs.** Il faut que l'un des deux ferme Glucose
  dans la seconde qui suit, ou qu'il ait une version plus ancienne.
  *En attendant* : `Ctrl+Z`, puis « Ranger » encore, chacun son tour.
- **Une case glissée peut revenir à son ancien rang.** Dans un document partagé, quelqu'un supprime le storyboard au moment où vous
  y glissez une case, puis annule. Tout revient, vos mots aussi, mais la case est à la place d'avant.
  *En attendant* : glissez-la de nouveau.
- **Mis devant ou derrière sans réseau, un bloc reprend sa place d'avant au retour.** Dans un document partagé
  seulement ; son texte et sa position sont gardés.
  *En attendant* : refaites ce geste une fois relié.
- **Un lecteur d'écran ne lit rien de Glucose.** Une personne aveugle ne peut pas s'en servir.
  *En attendant* : l'export en Markdown (`Ctrl+E`, un nom en `.md`) lui donne les textes des cartes et des post-it, pas le reste
  du tableau.
- **Une liste très profonde se lit mal.** Vers le trente-septième niveau, le retrait prend toute la largeur du bloc.
  *En attendant* : élargissez le bloc. Le texte, lui, est entier.
- **Coller un texte énorme fige l'image un moment.** Trois secondes pour dix millions de signes, une quinzaine de romans, sur un
  ordinateur récent ; davantage au téléphone. Y écrire reste ensuite un peu lent.
  *En attendant* : rien n'est perdu, le texte arrive entier. Collez-le en plusieurs blocs.
- **L'arabe, l'hébreu, le chinois, le japonais et le coréen ne s'affichent pas.** Leurs lettres deviennent des carrés, ou se
  suivent mal. Le texte, lui, est entier : il s'enregistre, se copie et se cherche.
  *En attendant* : pour le lire, copiez-le dans une autre application.
- **Derrière un réseau d'entreprise qui ouvre le chiffrement pour l'inspecter, rien ne passe sur Mac et Android** : ni partage, ni
  IA du nuage, ni mise à jour. Glucose refuse la connexion. Sous Linux, il demande s'il faut croire le certificat de l'entreprise.
  Sous Windows, il le croit, comme les autres programmes : tout passe, et l'entreprise peut le lire.
  *En attendant* : la page [Pour une institution](INSTITUTION.md) donne les adresses à laisser passer.
- **Le zoom peut saccader.** Sur les très grandes cartes, et par moments au téléphone.
  *En attendant* : entrez dans une membrane, qui se montre alors seule, ou rangez une partie dans un dossier.
- **Les barres et la minicarte peuvent couvrir ce que vous regardez.** Au téléphone, l'aperçu d'une page qu'on vient de
  poser ; à l'ordinateur, la ligne qu'on écrit tout en bas à droite.
  *En attendant* : déplacez la vue. Dans l'interface neuve, la minicarte s'efface quand tout votre tableau tient à l'écran.
- **Sous Windows, une carte NVIDIA peut rendre l'image floue ou trop colorée.** Son application prend Glucose pour un
  jeu, et lui applique ses filtres.
  *En attendant* : le [guide](GUIDE.md#image-floue-ou-aux-couleurs-poussées-windows-carte-nvidia) dit lesquels éteindre.

## Ce que nous n'avons pas encore vérifié

- **La vitesse d'écriture dans un très long texte, sur un vrai téléphone.** Elle n'est mesurée que sur un téléphone
  imité.
  *En attendant* : si elle vous gêne, coupez le texte en plusieurs blocs, et dites-le-nous.
- **L'interface neuve, sur un vrai téléphone.** Elle est à l'essai, éteinte au départ. Nous ne l'avons touchée que sur un téléphone
  imité : ni son clavier à lui, ni ses vraies photos, ni l'encoche. Et jamais sur une tablette, ni sur un écran tactile sous Windows.
  *En attendant* : si elle vous gêne, le nom du document, puis « L'ancienne interface », la rend tout de suite.
- **Glucose sur un Mac, à la main.** Des machines l'ont ouvert, y ont écrit et l'ont rouvert, sur macOS 15 et 26. Personne n'a
  encore fait les trois pas de la première ouverture, ni touché le pavé.
  *En attendant* : gardez une copie de vos documents importants, et dites-nous ce que vous voyez.
- **Un Mac à puce Intel, sous macOS 26, peut rester plusieurs minutes sans rien montrer.** Seulement si Glucose s'est arrêté net
  la fois d'avant et qu'une version neuve existe : il la propose avant d'ouvrir sa fenêtre, et macOS peut mettre plusieurs
  minutes à montrer cette question, ou ne pas la montrer. Le forcer à quitter puis le rouvrir la repose. Vu sur un Mac d'essai.
  *En attendant* : téléchargez la version neuve depuis la page, et remplacez Glucose dans Applications ; il s'ouvre alors
  sans rien demander.
- **Le clavier d'un Mac.** `Cmd`, `Option`, et `Ctrl` avec un clic : seules des épreuves automatiques les ont joués.
  *En attendant* : si un raccourci ne répond pas, le menu du clic droit et la palette font la même chose.
- **Les vidéos sous Windows et sur Mac.** Seules des épreuves automatiques les y ont jouées.
  *En attendant* : dites-nous si elles marchent chez vous.

---

Un défaut manque ici ? [Signalez-le](https://github.com/shazamifius/GlucoseGit/issues/new/choose). Une faille de
sécurité se signale [en privé](.github/SECURITY.md) ; elle ne se décrit ici qu'une fois réparée.
