# Les graines du fuzz

Le point de départ de chaque cible : de vrais fichiers, en copie.

- `automerge_tauri/` : les fichiers d'épreuve de la caisse `automerge` 0.12.0 (`tests/fixtures` et
  `tests/fuzz-crashers`, licence MIT, © les auteurs d'Automerge), précédés d'un octet nul (la cible
  les lit alors tels quels).
- `canevas/` : un canevas d'Obsidian (JSON Canvas 1.0), avec les clés que Glucose y ajoute.
- `excalidraw/` : un dessin d'Excalidraw, écrit pour les épreuves : chaque sorte d'élément, une image de
  dix octets, un texte lié et un texte posé.
- `json_tauri/` : un projet de Glucose Tauri en JSON, celui des épreuves du fuzz maison.
- `fichier_glucose/` et `geste/` : les fichiers écrits par Glucose que gardent les épreuves
  (`crates/glucose-core/tests/persist_fixture/`).
- `miniature/` : deux de ces documents, le plus vieux format et le plus récent.
- `dbus/` : de vrais messages, capturés sur le bus de session d'un poste Linux le 16/12/2026 (les
  appels de Glucose, `Hello`, un signal, une erreur du portail, des réponses de `ReadOne` et `Read`) :
  aucun nom ni identifiant de compte, seulement des noms de bus éphémères.
- `image/` : une photo de 24 pixels par format et par cas que Glucose lit, écrite par de vrais
  encodeurs (ImageMagick, depuis l'icône de Glucose, le 17/12/2026) : PNG RGBA, gris, à palette et
  sur seize bits ; JPEG de base, progressif 4:4:4, et tourné par l'EXIF (orientation 6) ; GIF animé ;
  WebP avec et sans perte ; BMP. Et `deux-milliards-de-lignes.png`, que le fuzz a trouvée le
  28/12/2026 : vingt-quatre points de large, deux milliards de haut d'après son en-tête. Ses sommes de
  contrôle sont refaites : le fuzz ne les vérifie pas, Glucose si.
