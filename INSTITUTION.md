# Glucose, pour une institution

Cette page est pour la personne qui doit dire oui ou non à Glucose sur les postes d'une institution. Elle
dit ce qui sort de la machine, comment le couper, comment vérifier un fichier, et ce que nous ne
garantissons pas. Tout s'y vérifie dans le code, et chaque ligne dit où.

*Relue sur le code du 23 décembre 2026.*

## En bref

- **Glucose est une bêta**, écrite par une seule personne avec l'aide d'une IA. Aucune société, aucun
  contrat, aucun audit extérieur.
- **Les documents sont des fichiers sur le disque.** Sans réseau, Glucose s'ouvre et travaille.
- **Un poste neuf ne fait qu'une demande de lui-même** : à GitHub, « y a-t-il une version plus récente ? ».
  Elle se coupe. Tout le reste attend un geste ou un accord de l'utilisateur.
- **Il n'existe pas encore de réglage d'administrateur** qui coupe et verrouille tout. Aujourd'hui, seul le
  pare-feu le fait : les adresses sont plus bas.
- **Pour un premier essai** : un poste isolé, sans données sensibles.

## Ce qui sort de la machine

Aucun port n'est ouvert : Glucose n'écoute pas sur le réseau. Il se connecte dans les cas ci-dessous.

| | au départ | quand | ce qui part | vers |
|---|---|---|---|---|
| **La recherche de mise à jour** | **allumée** si Glucose vient d'un installeur, de l'AppImage, d'un paquet ou de l'APK ; absente sous NixOS et d'une compilation à soi | au lancement, puis au retour au premier plan, au plus une fois par heure | une demande de `latest.json` ; l'installeur, après un accord | `github.com`, `release-assets.githubusercontent.com` |
| **Le journal technique** | **éteint** : une question, une fois | à la fin d'une session, ou au lancement suivant | des mesures et les plantages, jamais un document ni un nom ([`TELEMETRIE.md`](TELEMETRIE.md)) ; gardés 90 jours | `glucose-boite-noire.telemetrie.workers.dev`, chez Cloudflare, au compte de l'auteur |
| **Le canevas partagé** | **éteint** | quand on partage ou qu'on rejoint ; il se relie de nouveau au lancement suivant, tant qu'on ne l'a pas quitté | les gestes, les curseurs et les photos, chiffrés par une clé que le relais n'a pas (ChaCha20-Poly1305) | `glucose-porte.telemetrie.workers.dev`, au même compte |
| **La porte aux IA du nuage** | **éteinte** | quand on l'ouvre ; elle se rouvre au lancement suivant, tant qu'on ne l'a pas fermée | ce que l'IA autorisée lit du document ouvert. Le relais le voit passer **en clair** ; son code n'en garde rien | le même relais, puis le fournisseur de l'IA |
| **L'identité d'une IA** | **éteinte**, avec la porte | quand une IA demande à entrer, **avant** la question à l'utilisateur | une demande de la page où cette IA dit qui elle est | l'adresse `https://` que l'IA donne |
| **L'API de Google** | **éteinte** : il faut donner une clé | à chaque message | la conversation, et ce que le modèle lit du document ouvert | `generativelanguage.googleapis.com` |
| **Une image venue du web** | à chaque geste | quand on dépose ou partage une image dont on n'a que l'adresse, ou dont le site a une plus grande copie | une demande de l'image, ou de sa page | le site de l'image |
| **Un plugin** | **éteint** | quand on en installe un par son adresse | des demandes de trois fichiers de réglages, jamais du code | `api.github.com`, `raw.githubusercontent.com` |
| **Un lien** | — | Ctrl + clic | rien : le navigateur du poste s'ouvre | — |

Une IA installée **sur le poste** (Claude Code, par exemple) peut aussi lire et écrire le document, par un
canal local réservé au même compte, après un accord. Glucose n'envoie alors rien lui-même ; ce que cette IA
transmet à son fournisseur dépend d'elle.

**Où le lire** : `crates/glucose-desktop/src/plateforme.rs` est la porte de toutes les demandes web,
`plateforme/websocket.rs` celle des deux liaisons continues (partage, IA). Les adresses sont écrites dans
`mise_a_jour/cycle.rs`, `telemetrie.rs`, `agents/publique.rs`, `ia/gemini.rs` et `plugins.rs`.

**Le mandataire (proxy)** : sous Windows, Glucose suit celui du système. Ailleurs, les demandes web suivent
les variables habituelles (`HTTPS_PROXY`…), mais le partage et la porte aux IA se connectent en direct.

## Comment le couper aujourd'hui

- **Les mises à jour** : la variable d'environnement `GLUCOSE_SANS_MISE_A_JOUR=1`, posée pour tout le poste.
  Ou, par l'utilisateur, « Réglages… », puis « Mises à jour… ».
- **Le journal technique** : répondre « non ». La réponse vit dans `telemetrie.txt`, dans le dossier de
  Glucose de chaque compte (`%LOCALAPPDATA%\Glucose` sous Windows, `~/.local/state/glucose` ailleurs). Un
  déploiement peut y poser d'avance ces deux lignes, et la question ne paraît pas :

  ```text
  envoyer=non
  vue=oui
  ```

- **Le reste** ne s'allume pas seul, mais rien n'empêche un utilisateur de l'allumer. **Ce qui l'empêche
  aujourd'hui, c'est le pare-feu** : bloquer `glucose-porte.telemetrie.workers.dev` coupe le partage et la
  porte aux IA ; `glucose-boite-noire.telemetrie.workers.dev`, le journal technique ;
  `generativelanguage.googleapis.com`, l'API de Google.

La variable et le fichier ne sont **pas des verrous** : un utilisateur averti peut les changer.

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

- **La stabilité** : c'est une bêta. Un document écrit par une version récente est refusé par une plus
  ancienne, donc tout le parc se met à jour ensemble.
- **La continuité** : une seule personne tient le projet, et ses serveurs. Si elle s'arrête, il reste le code,
  sous licence [MIT](LICENSE), et les documents, qui vivent sur vos disques et s'exportent en Markdown, en SVG
  et en PNG.
- **Un regard extérieur** : personne d'extérieur n'a audité le code, ni le chiffrement du partage.
- **Un cadre juridique** : aucun accord de sous-traitance des données (RGPD), aucun délai de réponse promis.
- **L'effacement d'un canevas partagé** : le relais garde ses gestes chiffrés sans limite de durée. On peut
  fermer la salle aux nouveaux venus, pas encore l'effacer.
- **Des constructions reproductibles** : nous n'avons pas vérifié que deux compilations donnent le même fichier.

Une question, un manque dans cette page : les
[Discussions](https://github.com/shazamifius/GlucoseGit/discussions).
