# Glucose, pour une institution

Cette page est pour la personne qui doit dire oui ou non à Glucose sur les postes d'une institution. Elle
dit ce qui sort de la machine, comment le couper, comment vérifier un fichier, et ce que nous ne
garantissons pas. Tout s'y vérifie dans le code, et chaque ligne dit où. Les
numéros de fiche et de 🐞 du code renvoient à un carnet de travail qui n'est pas public.

*Relue sur le code du 23 décembre 2026.*

## En bref

- **Glucose est une bêta**, écrite par une seule personne avec l'aide d'une IA. Aucune société, aucun
  contrat, aucun audit extérieur.
- **Les documents sont des fichiers sur le disque.** Sans réseau, Glucose s'ouvre et travaille.
- **Un poste neuf ne demande qu'une chose de lui-même** : à GitHub, « y a-t-il une version plus récente ? ». Au
  lancement, puis au plus une fois par heure. Elle se coupe. Tout le reste attend un geste ou un accord de l'utilisateur.
- **L'administrateur du poste coupe ce qu'il veut, ou tout**, et l'utilisateur ne peut pas le rallumer dans
  Glucose : [plus bas](#le-couper-pour-tout-le-poste).
- **Pour un premier essai** : un poste isolé, sans données sensibles.

## Ce qui sort de la machine

Aucun port n'est ouvert : Glucose n'écoute pas sur le réseau. Il se connecte dans les cas ci-dessous.

| | au départ | quand | ce qui part | vers |
|---|---|---|---|---|
| **La recherche de mise à jour** | **allumée** si Glucose vient d'un installeur, de l'AppImage, d'un paquet, de l'APK ou de Nix ; absente d'une compilation à soi | au lancement, puis au retour au premier plan, au plus une fois par heure | une demande de `latest.json` ; l'installeur, après un accord. Pris dans Nix : une demande de `publie.json`, et rien ne s'installe | `github.com`, `release-assets.githubusercontent.com` ; sous Nix, `raw.githubusercontent.com` |
| **Le journal technique** | **éteint** : une question, une fois | à la fin d'une session, ou au lancement suivant | des mesures et les plantages, jamais un document ni un nom ([`TELEMETRIE.md`](TELEMETRIE.md)) ; gardés 90 jours | `glucose-boite-noire.telemetrie.workers.dev`, chez Cloudflare, au compte de l'auteur |
| **Le document partagé** | **éteint** | quand on partage ou qu'on rejoint ; il se relie de nouveau au lancement suivant, tant qu'on ne l'a pas quitté | les gestes, les curseurs et les photos, chiffrés par une clé que le relais n'a pas (ChaCha20-Poly1305) | `glucose-porte.telemetrie.workers.dev`, au même compte |
| **La porte aux IA du nuage** | **éteinte** | quand on l'ouvre ; elle se rouvre au lancement suivant, tant qu'on ne l'a pas fermée | ce que l'IA autorisée lit des documents que l'utilisateur lui a ouverts. Le relais le voit passer **en clair** ; son code n'en garde rien | le même relais, puis le fournisseur de l'IA |
| **L'identité d'une IA** | **éteinte**, avec la porte | quand une IA demande à entrer, **avant** la question à l'utilisateur | une demande de la page où cette IA dit qui elle est | l'adresse `https://` que l'IA donne, refusée si elle mène à ce poste ou au réseau local ; aucun renvoi n'est suivi. Derrière un mandataire, c'est lui qui joint l'adresse, et ses règles valent |
| **L'API de Google** | **éteinte** : il faut donner une clé | à chaque message | **toute la conversation**, avec tout ce que le modèle a lu du document : les textes, leurs auteurs, et des textes retirés s'il a lu l'histoire ; jamais l'image d'une photo. Avec une clé gratuite, Google peut s'en servir et des personnes le lire, sauf dans l'Espace économique européen, en Suisse et au Royaume-Uni ([ses conditions](https://ai.google.dev/gemini-api/terms), lues le 30/12/2026) | `generativelanguage.googleapis.com` |
| **Une image venue du web** | à chaque geste | quand on dépose ou partage une image dont on n'a que l'adresse, ou dont le site a une plus grande copie | une demande de l'image, ou de sa page ; en clair si son adresse commence par `http://` | le site de l'image |
| **Un plugin** | **éteint** | quand on en installe un par son adresse | des demandes de trois fichiers de réglages, jamais du code | `api.github.com`, `raw.githubusercontent.com` |
| **Un lien** | — | Ctrl + clic | rien : le navigateur du poste s'ouvre, ou son logiciel de courriel pour un lien `mailto:` | — |

Une IA installée **sur le poste** (Claude Code, par exemple) peut aussi lire et écrire le document, par un
canal local réservé au même compte, après un accord. Glucose n'envoie alors rien lui-même ; ce que cette IA
transmet à son fournisseur dépend d'elle.

**Où le lire** : `crates/glucose-desktop/src/plateforme/politique.rs` dit ce que l'administrateur a coupé ;
rien ne sort sans le lui demander. `crates/glucose-desktop/src/plateforme.rs` est la porte de toutes les demandes web,
`plateforme/websocket.rs` celle des deux liaisons continues (partage, IA). Les adresses sont écrites dans
`mise_a_jour/cycle.rs`, `telemetrie.rs`, `agents/publique.rs`, `ia/gemini.rs` et `plugins.rs`.

**Le nom sous lequel Glucose se présente** : « Glucose ». Pour aller chercher une image du web, celui de Chrome sous
Windows, suivi de « Glucose » : des sites d'images refusent un programme qu'ils ne connaissent pas. Dans un journal de
pare-feu, cherchez « Glucose » à la fin du nom. Le lien du document partagé et de la porte aux IA n'en porte un que sous
Windows.

**Le mandataire (proxy)** : tout ce qui sort le suit, les demandes web comme le partage et la porte aux IA.

- **Sous Windows**, c'est celui du système.
- **Ailleurs**, ce sont les variables habituelles, avec les règles de `curl` : `HTTPS_PROXY`, sinon `ALL_PROXY` ;
  `NO_PROXY` nomme ce qui se joint en direct (`intranet.exemple.fr`, `10.0.0.0/8`, `*`). Un nom et un mot de passe
  s'écrivent dans l'adresse : `http://nom:motdepasse@mandataire.exemple.fr:3128`.
- **Il doit laisser passer un tunnel** (`CONNECT`) vers le port 443 des adresses du tableau. Le chiffrement se fait
  dedans, avec le serveur : le mandataire ne lit rien. S'il ouvre lui-même le chiffrement pour l'inspecter, Glucose
  refuse la connexion. Sous Linux, il demande alors à l'utilisateur s'il croit le certificat ajouté à l'ordinateur, et
  lui dit qui pourra lire quoi ; les document partagés restent chiffrés de bout en bout.
- **Ce que Glucose ne sait pas suivre, il le dit et ne sort pas** : un mandataire SOCKS, une identité NTLM ou Kerberos.
  Il ne lit pas les réglages du bureau (GNOME, KDE, macOS), ceux d'Android, ni un fichier de configuration automatique (PAC).

## Le couper pour tout le poste

Un réglage que seul un administrateur écrit. Il ne sait que couper : ce qu'il laisse permis attend toujours
l'accord de l'utilisateur.

- **Sous Linux**, le fichier `/etc/glucose/politique.txt`, une ligne par chose à couper :

  ```text
  # tout ce qui sort de Glucose, y compris ce qu'une version future ajouterait
  tout=coupe
  ```

- **Sous Windows**, la clé de registre `HKLM\Software\Policies\Glucose` : une valeur de type chaîne
  (`REG_SZ`) par chose à couper, qui vaut `coupe`. La stratégie de groupe et Intune la posent, avec le modèle
  fourni : [`outils/installeur/politique/`](outils/installeur/politique/). À la main :

  ```text
  reg add HKLM\Software\Policies\Glucose /v tout /d coupe
  ```

| nom | ce qu'il coupe |
|---|---|
| `tout` | tout, et ce qu'une version future ajouterait |
| `mises-a-jour` | la recherche de mise à jour, et l'installation |
| `journal` | le journal technique, et la question qui le propose |
| `partage` | le document partagé |
| `ia-du-nuage` | la porte aux IA du nuage, et la demande de leur identité |
| `ia-de-google` | l'API de Google |
| `ia-du-poste` | les IA installées sur le poste, et les commandes du terminal qui lisent ou écrivent un document |
| `images-du-web` | les images venues du web |
| `plugins` | la recherche et la mise à jour d'un plugin |

**Une faute ferme tout.** Un nom inconnu, une autre valeur que `coupe`, un fichier vide ou illisible : tout est
coupé, et « Réglages… » dit la ligne fautive. Seule l'absence du fichier, ou une clé absente ou vide, laisse
tout permis.

**Ce que voit l'utilisateur** : « Réglages… » dit que le poste est géré, et ce qui est coupé. Un bouton coupé
reste à sa place, et dit qui l'a coupé.

**Vérifier un poste** : `glucose --politique` écrit chaque nom, `coupe` ou `permis`, et d'où il le tient. Le
réglage se lit au lancement : après un changement, il faut relancer Glucose.

**Aucune variable d'environnement ne passe devant**, ni les deux qui changent l'adresse d'un serveur : `GLUCOSE_RELAIS`
(le relais) et `GLUCOSE_SERVEUR_JOURNAL` (le journal technique).

**Ce qu'il ne fait pas** :

- il règle Glucose, pas le poste : qui peut lancer un autre programme peut en lancer un sans ce réglage. **Le
  pare-feu reste la garde** ; les adresses sont dans le tableau du haut ;
- un lien ouvert par Ctrl + clic part dans le navigateur du poste : c'est à lui de le retenir ;
- l'accord donné au journal technique, puis repris, laisse une demande d'effacement : `journal` coupé, elle
  attend qu'on le rouvre ;
- il n'existe pas encore pour Android.

**Sans administrateur**, un utilisateur coupe lui-même les mises à jour (« Réglages… », ou la variable
`GLUCOSE_SANS_MISE_A_JOUR=1`) et le journal technique (répondre « non »). Le reste est éteint au départ.

**Son propre relais** : le code du serveur est dans [`outils/porte/`](outils/porte/), et `GLUCOSE_RELAIS`
donne son adresse à Glucose. Rien ne passe alors par celui de l'auteur.

## Vérifier un fichier avant de l'installer

Trois preuves accompagnent chaque version. Dans les exemples, `FICHIER` est le fichier téléchargé.

**1. Il a été construit par GitHub, depuis ce dépôt.** Chaque fichier a une preuve d'origine
([SLSA](https://slsa.dev), signée par Sigstore) : elle dit quel dépôt, quel commit et quelle recette
([`publier.yml`](.github/workflows/publier.yml)) l'ont produit. Avec l'outil de GitHub, connecté à un compte :

```bash
gh attestation verify FICHIER --repo shazamifius/GlucoseGit
```

La réponse montre le commit. Un fichier changé d'un seul octet est refusé.

**2. Il porte la signature de Glucose** (minisign), celle que Glucose vérifie avant de poser une mise à jour.
Le fichier `.sig` publié à côté est la signature, en base64 :

```bash
base64 -d FICHIER.sig > FICHIER.minisig
minisign -Vm FICHIER -P RWS9GkwSC4p6r/zPKDhwZvX/vvSJBCpP7b9OKh8Fie8iM1UT7SJhJUTk
```

**3. La liste de ce qu'il contient** (SBOM, au format SPDX) : `Glucose_<version>_sbom.spdx.json`, publiée avec
la version, et attestée comme les fichiers.

**Ce qui manque** : la signature que Windows reconnaît (Authenticode). C'est pourquoi Windows affiche un
avertissement. Sur un parc, vérifiez le fichier une fois, puis distribuez-le par vos propres outils.

## Ce que nous suivons, et ce que nous ne suivons pas

**Suivi** :

- **les dépendances**, comparées à la base des failles connues (RustSec) à chaque changement et chaque semaine ;
- **le code**, lu par CodeQL à chaque changement ; les fichiers qu'on peut recevoir d'un inconnu, essayés au
  hasard chaque nuit ;
- **une version ne se publie pas** si les épreuves ne sont pas vertes sous Windows, Linux et macOS, ou si une
  alerte de sécurité est ouverte ;
- **un signalement privé** pour une faille : [`SECURITY.md`](.github/SECURITY.md).

**Pas suivi** :

- **les bêtas d'avant** : une correction arrive dans la version suivante, jamais dans une ancienne ;
- **Glucose 1 (Tauri)** : figée, sans correctif ;
- **une dépendance n'a plus de mainteneur**, `ttf-parser` (elle lit les polices ; RUSTSEC-2026-0192). Aucune faille n'y
  est connue ; l'exception est écrite dans [`deny.toml`](deny.toml).

## Ce que nous ne garantissons pas

- **La stabilité** : c'est une bêta. Ses défauts, d'abord ceux qui peuvent perdre un texte ou le montrer, sont
  écrits dans [Défauts connus](DEFAUTS-CONNUS.md). Un document écrit par une version récente est refusé par une plus
  ancienne, donc tout le parc se met à jour ensemble. Le format gelé et un canal stable viendront avec la 2.0,
  pas avant : d'ici là, le format change encore, et appeler une version « stable » serait faux.
- **La continuité** : une seule personne tient le projet, et ses serveurs. Si elle s'arrête, il reste le code,
  sous licence [MIT](LICENSE), et les documents, qui vivent sur vos disques et s'exportent en Markdown, en SVG
  et en PNG.
- **Un regard extérieur** : personne d'extérieur n'a audité le code, ni le chiffrement du partage. Ce
  chiffrement (ChaCha20-Poly1305) est écrit par nous. Nos épreuves le comparent, octet pour octet, à la norme
  (RFC 8439) et à une bibliothèque connue, `ring`, sur des centaines de messages tirés au hasard
  (`crates/glucose-desktop/tests/chiffre_contre_ring.rs`). Le calcul d'empreintes (SHA-256), qui tire les clés d'un
  document de son code d'invitation, est écrit par nous aussi, et comparé à `ring` au même endroit. Cela attrape une
  erreur ; ce n'est pas un audit.
- **L'accessibilité** : un lecteur d'écran ne lit rien de Glucose, et aucune norme (RGAA, WCAG) n'a été
  vérifiée. Une personne aveugle ne peut pas s'en servir.
- **Un cadre juridique** : aucun accord de sous-traitance des données (RGPD), aucun délai de réponse promis.
- **Un délai d'effacement d'un document partagé** : le relais garde ses gestes chiffrés tant que celui qui l'a
  partagé ne les efface pas (Partager › « Arrêter de partager »), ou n'en change pas les codes.
  Aucun partage ne s'efface de lui-même. Effacé, il disparaît tout de suite du relais ; Cloudflare, qui
  l'héberge, peut revenir [30 jours en arrière](https://developers.cloudflare.com/durable-objects/api/storage-api/)
  sur ce stockage, et ne dit pas si un effacement y échappe. Chacun garde son propre fichier.
- **Des constructions reproductibles, en partie** : pour Linux et Windows, deux compilations du même commit,
  sur deux machines neuves et dans deux dossiers différents, donnent le même programme, à l'octet près (vérifié
  le 23 décembre 2026 ; tout le monde peut le refaire : `.github/workflows/reproductible.yml`). Nous ne l'avons
  pas vérifié pour les installeurs et les paquets qui le contiennent, ni pour macOS et Android.

Une question, un manque dans cette page : les
[Discussions](https://github.com/shazamifius/GlucoseGit/discussions).
