**Glucose {version}** — un canevas infini où poser textes, photos, scripts et flèches, et les relier. Sous Windows, Mac, Linux et Android.

**Quel fichier prendre ?** Windows : `setup.exe`. Mac : `mac.zip`. Android : `android.apk`. Linux : `AppImage` partout, ou `.deb` pour Debian et Ubuntu, `.rpm` pour Fedora. Les autres, dont les `.sig`, servent à Glucose lui-même : ne les téléchargez pas.

**Ce qui change depuis la 2.0.4-beta.57** — l'on voit qui a accès à un document ; un document se jette et se reprend ; Glucose pèse moins, au téléphone surtout ; et un document qui le fait tomber ne l'empêche plus de s'ouvrir.

**Vos documents**
* **« Partager » dit qui voit le document** : une ligne par personne, présente ou non ; les IA et les programmes qui peuvent le lire ; et, si vous avez quitté le partage, que les autres, eux, y sont encore.
* **Il sait arrêter le partage.** Chacun garde ce qu'il a déjà. Si le réseau tombe avant la réponse, Glucose le dit au lieu de promettre. Le code qui permet tout l'annonce avant d'exister.
* **« Jeter ce document »** l'envoie à la corbeille de l'ordinateur ; au téléphone, parmi les documents jetés. Sans corbeille, Glucose refuse : rien n'est effacé à la place. C'est tout en bas du menu : clic droit dans le vide, ou deux touchers au téléphone ; dans la nouvelle interface, sous le nom du document.
* **« Reprendre » le rend**, avec son partage. Jeter un document partagé ne l'enlève pas aux autres : Glucose vous le rappelle.
* **« Supprimer » a sa place à lui** : il ne se met plus là où « Entourer » se trouvait, dans la nouvelle interface. Supprimer plusieurs blocs le dit, avec « Annuler » à côté.
* **Un texte supprimé par l'un et récrit par l'autre, sans se voir** : chacun lit ce qui s'est passé, et où le retrouver.

**Il pèse moins, et ne tombe plus deux fois**
* **Derrière une autre application, Glucose rend la mémoire de ses photos.** Android le fermait pour la reprendre. Les photos se relisent quand vous revenez.
* **Ses lettres ne se préparent plus toutes d'avance**, seulement celles qu'on voit : environ 45 Mo de moins sur ordinateur, 60 sur un téléphone virtuel.
* **Sous Linux, la mémoire de l'ouverture revient au système** : 26 Mo de moins sur un vrai document, 100 sur cent mille textes.
* **Un document qui a fait tomber Glucose ne se rouvre plus tout seul.** Au lancement suivant, Glucose le dit et vous laisse choisir : le rouvrir, ou plus tard. Le document n'est pas touché.
* **Un document trop grand pour la mémoire libre ne s'ouvre pas, et Glucose dit pourquoi.** Il reste intact. Un document que cet appareil a déjà ouvert s'ouvre toujours. Coller, ou entrer dans un partage, demande aussi d'abord si la place suffit.

**À l'écran**
* **Une photo que la carte graphique ou le disque refuse est redemandée**, au lieu de laisser un trou.
* **Un tableau de très nombreuses colonnes se lit** : trop serré pour son bloc, il s'écrit comme il a été tapé. L'élargir rend la grille.
* **Raccourcir un texte rend toujours ses voisins à la même place.** Il arrivait, rarement, qu'ils reviennent ailleurs.
* **La fenêtre de lumière a trois couleurs au choix**, dans *Réglages → Essais…*. Dix mille formules sur une ligne se collent sans attendre.
* **Au téléphone**, le premier nom du chemin se touche ; « Recadrer » est au milieu de la rangée d'une photo, et dit « Fini » quand il est armé. Après « Annuler », le message dit « Geste annulé ».

**Installer sur Mac, toujours à l'essai**

* **Un seul fichier, `Glucose_{version}_mac.zip`**, pour les puces Apple et les Mac Intel. Double-cliquez dessus, puis glissez Glucose dans le dossier Applications.
* **La première ouverture demande trois pas**, parce qu'Apple ne connaît pas Glucose : nous ne payons pas son inscription. Il n'y a rien trouvé de mauvais, et ne dit pas non plus qu'il est sûr.
  1. Ouvrez Glucose : macOS l'arrête. Fermez sa fenêtre, sans le mettre à la corbeille.
  2. Menu Apple › Réglages Système › Confidentialité et sécurité ; descendez jusqu'à « Sécurité », et cliquez « Ouvrir quand même ». Ce bouton reste environ une heure.
  3. Confirmez, avec le mot de passe de votre Mac.
* **Ensuite, un double-clic suffit**, et Glucose vous propose les versions suivantes : un oui, et il se met à jour lui-même. Ouvert depuis Téléchargements, il vous dit de l'y glisser.
* **Vous aviez déjà Glucose sur ce Mac ?** Cette version-là (la 1) ne vous proposera pas celle-ci : téléchargez-la ici, puis remplacez l'ancienne dans Applications.
* **Ce qui est essayé**, sur quatre Mac de GitHub (macOS 15 et 26, puces Apple et Intel) : ouvrir, écrire, rouvrir ; et sur trois d'entre eux, passer d'une version à la suivante ; celui à puce Intel sous macOS 26 y met parfois plusieurs minutes, ou n'y arrive pas (voir les défauts connus). **Ce qui ne l'est pas** : l'application glissée à la main dans Applications, et ces trois pas faits par une main, le pavé tactile, un macOS plus ancien. Si vous avez un Mac, [dites-nous ce que vous voyez](https://github.com/shazamifius/GlucoseGit/discussions).

**Avant d'installer : mettez à jour toutes vos machines, téléphone compris.** La beta.34 ouvre les documents de celle-ci, sauf ceux où vous avez choisi un contour ou éteint un halo : il leur faut la beta.55. Une version d'avant la beta.13 n'en ouvre aucun, et dans un document partagé, elle ne voit pas les textes neufs.

* **Vous venez de la beta.56 ou d'avant ?** La [2.0.4-beta.57](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.57) ne se fige plus quand on revient dans un document partagé, même après un mois d'absence, garde vos réglages au téléphone, et propose d'elle-même la nouvelle interface. **Elle ferme aussi quatre défauts de sécurité, alors mettez à jour** : sous Windows, Glucose pouvait charger une bibliothèque qui n'était pas celle du système ; un fichier copié par une autre application pouvait lui faire contacter un autre ordinateur sans vous le demander ; sous Linux, des fichiers de passage vivaient dans un dossier commun à tous les comptes ; et votre clé de Gemini pouvait partir ailleurs que chez Google. Sa page dit le reste.
* **Vous venez de la beta.55 ou d'avant ?** La [2.0.4-beta.56](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.56) apporte une interface plus calme et d'autres lumières, à allumer dans *Réglages → Essais…*, relie deux textes en deux touches, et retrouve un mot mal écrit. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.54 ou d'avant ?** Depuis la [2.0.4-beta.55](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.55), ce que vous écrivez au téléphone n'attend plus vos photos, deux personnes qui récrivent le même texte gardent leurs deux versions, et chaque document a sa conversation avec l'IA. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.53 ou d'avant ?** La [2.0.4-beta.54](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.54) ne se ferme plus quand on fait défiler un long texte qui contient un tableau ou un trait, suit un document déplacé pendant qu'on y écrit, finit d'écrire avant qu'Android ne ferme Glucose, et rend une mise à jour interrompue sans danger sous Windows. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.52 ou d'avant, sur un téléphone à puce PowerVR ?** La [2.0.4-beta.53](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.53) n'y dessine plus par Vulkan, par prudence : un de ces téléphones s'est figé en entier. Sa page dit tout ce qu'elle a changé.
* **Vous venez de la beta.49 ou de la beta.48 ?** En revenant dans un document partagé, les blocs posés par les autres pouvaient rester invisibles, sans être perdus : c'est réparé depuis la [2.0.4-beta.50](https://github.com/shazamifius/GlucoseGit/releases/tag/v2.0.4-beta.50), qui prépare aussi une très grande photo avec bien moins de mémoire. Mettez à jour tous les appareils du partage. Sa page dit tout ce qu'elle a changé.
* **D'une version plus ancienne ?** Mettez à jour tous vos appareils, téléphone compris, surtout ceux qui partagent un document : des défauts de sécurité et des textes perdus ont été réparés depuis. [Toutes les versions](https://github.com/shazamifius/GlucoseGit/releases), chacune avec ce qu'elle a changé.

{defauts}
