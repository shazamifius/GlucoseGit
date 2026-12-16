# Les graines du fuzz

Le point de départ de chaque cible : de vrais fichiers, en copie.

- `automerge_tauri/` : les fichiers d'épreuve de la caisse `automerge` 0.12.0 (`tests/fixtures` et
  `tests/fuzz-crashers`, licence MIT, © les auteurs d'Automerge), précédés d'un octet nul (la cible
  les lit alors tels quels).
- `json_tauri/` : un projet de Glucose Tauri en JSON, celui des épreuves du fuzz maison.
- `fichier_glucose/` et `geste/` : les fichiers écrits par Glucose que gardent les épreuves
  (`crates/glucose-core/tests/persist_fixture/`).
- `dbus/` : de vrais messages, capturés sur le bus de session d'un poste Linux le 16/12/2026 (les
  appels de Glucose, `Hello`, un signal, une erreur du portail, des réponses de `ReadOne` et `Read`) :
  aucun nom ni identifiant de compte, seulement des noms de bus éphémères.
