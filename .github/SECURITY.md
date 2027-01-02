# Politique de sécurité

## Signaler une vulnérabilité

**N'ouvrez pas d'issue publique** pour une faille de sécurité. Utilisez le signalement privé de
GitHub : onglet [Security](https://github.com/shazamifius/GlucoseGit/security), puis
« Report a vulnerability ».

Indiquez si possible :

- ce que permet la faille, et ce qu'elle expose ;
- comment la reproduire, avec le fichier en cause s'il y en a un ;
- la version concernée (le commit, ou la release) et votre système.

Un accusé de réception arrive en général sous quelques jours, puis des nouvelles de la
correction.

## Versions suivies

| Version | Correctifs de sécurité |
|---|---|
| **Glucose Rust**, branche `main` | oui |
| **Glucose Tauri**, branche `tauri-v1.0.1` et releases `v0.2.0` à `v1.0.2-beta.1` | **non** : cette version est figée |

## Ce qu'il faut surveiller

Glucose est une application locale : vos documents restent sur votre disque, sauf ce que vous choisissez
de partager, et rien n'écoute sur le
réseau. Mais il **se connecte** à Internet dans les cas ci-dessous, et seulement ceux-là :

| | quand | ce qui part | à qui |
|---|---|---|---|
| **La télémétrie** | seulement après votre « oui » à sa question ; un « non » efface ce qui a été envoyé | des mesures et les plantages ([TELEMETRIE.md](../TELEMETRIE.md)), jamais vos documents ; le serveur les oublie après 90 jours | un serveur Cloudflare de l'auteur |
| **Les mises à jour** | au lancement, puis au retour au premier plan, au plus une fois par heure ; l'installeur seulement après votre accord | une demande de `latest.json` | GitHub ; l'installeur n'est utilisé que si sa **signature** est valide |
| **Le canevas partagé** | quand vous partagez ou rejoignez | vos gestes, curseurs et photos, **chiffrés** (ChaCha20-Poly1305) par la clé du code d'invitation | un relais Cloudflare, **qui ne peut pas les lire** et garde les gestes, pas les photos, pour les retardataires, tant que celui qui l'a partagé ne les efface pas (« Arrêter de partager… ») ou n'en change pas les codes ; il voit leur taille, leur heure et votre adresse IP |
| **La porte aux IA du nuage** | fermée par défaut ; ouverte par vous, puis votre accord pour chaque IA | ce que l'IA lit **des documents et des membranes que vous lui ouvrez** (rien d'autre) | le même relais, qui **voit passer ces lectures en clair** (le chiffrement s'arrête chez Cloudflare ; son code ne garde rien), puis l'IA elle-même |
| **L'identité d'une IA** | porte ouverte, quand une IA demande à entrer, avant la question qui vous est posée | une demande de la page où elle dit qui elle est | l'adresse `https://` que l'IA donne, refusée si elle mène à votre appareil ou à votre réseau local ; aucun renvoi n'est suivi |
| **Parler à Gemini** (Google AI Studio) | seulement si vous donnez une clé, à chaque message | **toute la conversation**, avec tout ce que le modèle a lu du document, jamais l'image d'une photo ([le détail](../GUIDE.md#parler-à-lia-du-tiroir)) | Google |
| **Une image déposée depuis un navigateur** | quand le dépôt n'apporte qu'une adresse, ou que le site a une plus grande copie | une demande de l'image (ou de sa page, pour l'y trouver), sous le nom d'un navigateur, Chrome sous Windows, suivi de « Glucose » | le site de l'image |
| **Les greffons** | quand vous installez un greffon par son adresse GitHub | des demandes de fichiers | GitHub ; un greffon n'est que des **données** (thème, raccourcis), jamais du code |
| **Un lien** | Ctrl+clic | rien : votre navigateur s'ouvre, ou votre logiciel de courriel | — |

Pour un parc de machines — les adresses à filtrer, ce qui se coupe, comment vérifier un fichier publié — :
[Pour une institution](../INSTITUTION.md).

Ce qui reste à surveiller, sans réseau :

- **les fichiers `.glucose`** qu'on reçoit de quelqu'un d'autre : rien de ce qu'un document contient ne
  doit faire exécuter quoi que ce soit — seuls les liens `http://`, `https://` et `mailto:` s'ouvrent, et une tuile
  de fichier montre le fichier dans l'explorateur sans jamais le lancer ;
- **les images**, dont le décodage lit des octets qui peuvent être hostiles ;
- **le presse-papiers et le glisser-déposer**, qui apportent du contenu d'autres applications ;
- **la porte des agents de cette machine** (`glucose --mcp`, pour Claude Code et les autres) : une prise
  locale réservée à votre compte, et votre accord au premier appel.

**Une limite du canevas partagé** : un texte récrit des deux côtés en même temps garde d'habitude ses deux versions, côte à
côte. Pour tout autre champ d'un même élément (sa couleur, sa place…), **une seule valeur l'emporte**, dans l'ordre où le relais
les a reçues ; celle ou celui dont la valeur est remplacée en est averti à l'écran, et l'ancienne valeur
reste dans la Time Machine. Deux champs différents du même élément sont gardés tous les deux, en direct
comme au retour d'une absence. Un appareil resté sur une version publiée avant la bêta 13 peut, sur un élément
changé des deux côtés, garder sa version jusqu'à sa mise à jour.
