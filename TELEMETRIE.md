# Le journal technique de Glucose

Glucose peut envoyer, **si tu le veux**, le journal technique de tes sessions. Ce journal permet
de voir comment Glucose se comporte sur des machines que son auteur ne possède pas : un vieux
téléphone, une tablette, un autre système. Cette page dit exactement ce qui part, et ce qui ne
part jamais. Le code est public : tout ce qui est écrit ici se vérifie.

## Le journal ne part pas sans ton accord

À sa deuxième ouverture, Glucose te pose la question ; fermée sans réponse, elle revient à l'ouverture suivante. Si tu réponds « non », le
journal reste sur ton appareil, et rien d'autre ne change. **Pour l'éteindre, à tout moment** : clic droit sur le canevas, **Journal technique…**, puis « non ».
Plus rien ne part, et ce qui était parti s'efface.

**Un « oui » ne vaut que pour la suite** : la session en cours, depuis son ouverture, et les prochaines. Les journaux des sessions
d'avant ne partent jamais. Jusqu'à la bêta 58 comprise, la session où tu disais « oui » disait aussi comment celle d'avant
s'était finie ; la bêta 59 n'en dit plus rien. Les vieux journaux d'une session finie sans faute s'effacent d'eux-mêmes de ton appareil.

## Ce qui part

À la fin de chaque session (sous Android, au lancement suivant), et seulement si tu as dit oui, Glucose envoie le journal de cette
session ; ce qui n'a pas pu partir, faute de réseau par exemple, part à son retour, ou au lancement suivant. On y
trouve :

* le temps que chaque image a pris à dessiner, geste par geste (déplacer la vue, zoomer, glisser
  un nœud…) — en entier, sans le temps passé à attendre l'écran, et depuis combien de temps ta main
  attendait l'image qu'elle avait demandée ;
* **quand tu écris** : combien d'images ont suivi une touche, le temps qu'elles ont pris — cette fois l'attente de l'écran
  comprise —, et la longueur du plus long texte où tu as écrit, en caractères. Des nombres : jamais une touche, jamais un mot ;
* quand un geste a été trop lent — plus de dix millisecondes de travail par image, sans
  compter l'attente de l'écran —, les étapes du dessin
  qui l'ont ralenti, par leur nom fixé dans le code (« textures », « présenter »…) et leur
  durée ; et les mêmes, pour l'image la plus lente de la session, si elle a figé l'écran plus d'un dixième de seconde ;
* **l'heure où Glucose s'ouvre**, combien de temps la session a duré, quand l'appareil a démarré, et s'il a redémarré depuis la
  session d'avant ;
* la version de Glucose, le système (Windows, Linux, macOS, Android) et l'architecture du
  processeur (`x86_64`, `aarch64`), jamais son modèle ;
* la carte graphique qui dessine, **par ses numéros** — son fabricant, son modèle, son moteur
  (Vulkan, GL…), la version de son pilote, si elle est intégrée ou dédiée, la plus grande image qu'elle accepte, et comment
  ses images se succèdent devant l'écran (si chacune attend son balayage) —, jamais par le nom que
  donne son pilote ;
* l'état de la batterie, quand l'appareil en a une ;
* **ce que l'ordinateur fait**, en pourcentages, tant que Glucose dessine : tout l'ordinateur, Glucose,
  et son fil de dessin ; le nombre de cœurs ; combien de nœuds a le tableau et combien sont à l'écran
  — des nombres, jamais ce que le tableau contient ;
* comment la session a fini : fermée normalement, plantée (dans quel module du système, sa version, à quel endroit, avec quel
  code d'erreur), gelée, ou — au téléphone — fermée par le système : pour quelle raison, si Glucose était à l'écran ou derrière,
  et la mémoire qu'il occupait ;
* **ce que le lancement a rouvert** : rien, un travail pas encore enregistré ou ton dernier document, combien d'images il porte
  et son poids, combien de travaux attendaient ainsi, et la place du disque, libre et totale — jamais un nom de fichier ;
* **chaque étape d'une mise à jour** : proposée, reportée, acceptée, prête, échouée et pour quelle sorte de raison (le réseau, le
  disque…), et la version proposée ;
* quand Glucose rencontre une erreur interne (une « panique ») : **le fichier du code et la
  ligne** où elle a eu lieu — dans Glucose (`crates/glucose-desktop/src/app.rs`, ligne 412) ou dans
  une bibliothèque qu'il emploie (`wgpu-core-25.0.0/src/device.rs`) —, jamais son message, ni un
  chemin de l'ordinateur où Glucose a été compilé (le serveur refuse un chemin qui en porte un) ;
* quand quelque chose arrive à ton travail : une saisie qui s'est fermée sans que le document la porte, un document partagé
  qui se rouvre et cherche les autres, puis les retrouve ou non, deux personnes d'un document partagé qui voient la même chose ou
  non — le fait et l'instant, jamais un mot de ton texte, ni le code du document ;
* quand la carte graphique ne répond plus : lequel de ses quatre appels dure depuis plus de deux secondes, et l'instant ;
* au téléphone, les instants où Glucose passe derrière une autre application et en revient ;
* **la mémoire**, en mégaoctets, quand elle atteint un record de la session : ce que Glucose
  occupe en tout, ce qu'il tient d'images décodées, ce qu'il en a rendu au système, ce que ses
  décodages en cours prennent, ce qu'il a confié à la carte graphique — et ce que l'appareil
  laisse encore de libre ; ainsi que les instants où le système demande de rendre de la
  mémoire ;
* l'état du pavé tactile, pour comprendre une panne de navigation ;
* si la session est trop longue pour partir entière, combien de ses plus anciennes mesures ont été retirées.

**La liste complète, champ par champ**, est dans le [`LISEZ-MOI.txt`](crates/glucose-desktop/assets/journal-technique/LISEZ-MOI.txt)
que Glucose pose à côté du journal. Le serveur refuse un champ qu'il ne connaît pas, et une épreuve du code tombe si un seul de
ceux qu'il accepte n'y est pas expliqué.

Un identifiant tiré au hasard relie les sessions d'une même installation. Il ne dit rien de
toi.

## Ce qui ne part jamais

Le contenu de tes documents, leurs noms, tes images, tes textes, tes fichiers, ton nom, ton
adresse électronique. Les lignes du journal ne peuvent porter que des nombres et des mots
choisis à l'avance dans le code de Glucose. **Une exception, sous Windows, après un plantage** : le nom du fichier
de programme où il a eu lieu (`nvoglv64.dll`, par exemple), tel que Windows le donne, sans son dossier. Ce peut être celui d'un autre
logiciel, ou Glucose lui-même, sous le nom que tu aurais donné à son fichier. Le serveur vérifie chaque ligne, et refuse tout envoi
qui contient autre chose.

**Ton adresse IP n'est pas gardée** : le serveur ne la lit pas, et sa base n'a aucune place pour
elle. Cloudflare, qui l'héberge, la voit passer. Il note le jour où un journal arrive, pas l'heure ; le journal, lui, dit l'heure où Glucose s'est ouvert.

**À part, et sans te le demander** : au lancement, puis au plus une fois par heure quand tu y reviens, Glucose demande à
GitHub quelle est sa dernière version, lancé par Nix aussi. GitHub voit alors ton adresse IP, et rien de tes documents. Ce
n'est pas ce journal, et cela se coupe à part : « Version et mises à jour… » ([guide](GUIDE.md)).

## Voir ce qui part

Clic droit sur le canevas, puis **Voir ce qui part** : le dossier du journal s'ouvre. Chaque
fichier y est une session — son nom est l'heure où Glucose s'est ouvert —, une ligne par
évènement, et un double clic l'ouvre. Ce sont **exactement** ces lignes qui partent, avec
l'identifiant tiré au hasard et un numéro de session. Une session trop longue perd ses plus anciennes mesures, et une ligne
`coupee` le dit. Le fichier **`LISEZ-MOI.txt`** du dossier dit, colonne par colonne, ce que dit chaque
champ de chaque ligne.

Le dossier se trouve ici :

* sous Windows : `%LOCALAPPDATA%\Glucose\journal-technique\` ;
* sous Linux et macOS : `~/.local/state/glucose/journal-technique/` ;
* sous Android : dans le dossier privé de Glucose, que seul Glucose lit.

## Tout effacer

Réponds « non » à **Journal technique…**. Tout ce qui est parti de ton installation est effacé
du serveur, et un nouvel identifiant est tiré : ce qui partirait un jour ne serait plus relié à
ce qui a été effacé. Si le serveur ne confirme pas l'effacement (sans réseau, en panne, ou trop
de demandes à la fois), Glucose le dit à l'écran et la demande attend : il retient l'ancien
identifiant (le fichier `telemetrie-a-effacer.txt`, à côté du dossier du journal) et redemande
l'effacement à chaque lancement et au retour du réseau, jusqu'à ce que le serveur dise que c'est
effacé.

## Où vont les données

Sur un serveur Cloudflare Workers qui appartient à l'auteur de Glucose. Son auteur les lit, avec l'aide d'une IA (Claude,
d'Anthropic). Cloudflare les héberge. Elles ne sont ni vendues, ni données à d'autres. Jusqu'au 2 janvier 2027, cette page disait que
personne d'autre que lui n'y avait accès : c'était faux, l'IA les lisait déjà. **Il oublie de lui-même** : chaque nuit, toute session
reçue il y a plus de 90 jours est effacée. Le code du serveur est dans
[`outils/telemetrie/`](outils/telemetrie/).
