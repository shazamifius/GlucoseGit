#!/usr/bin/env bash
# **L'essai réel du 🐞 99** (fiche 329) : Alice, la version de ce dépôt ; Bob, une VRAIE version publiée
# (le binaire d'un `.deb`, son chargeur changé par `patchelf --set-interpreter` pour NixOS), dans la
# salle d'un relais local (`npx wrangler dev --ip 127.0.0.1 --port 8787` dans `outils/porte`). Alice
# pose un texte libre (schéma 9) : face à la bêta 6, Alice doit lire « Si « … » a encore la bêta 6 … » ;
# face à la bêta 11, rien. Chaque étape est capturée ; regarder CHAQUE image.
#
#   bash outils/porte/essai/essai_salle_ancienne.sh <dossier> <binaire de Bob> [bob-partage|alice-partage] [relais]
#
# `bob-partage` (par défaut) : Bob partage, Alice rejoint. `alice-partage` : l'inverse — une bêta 6 qui
# rejoint une base au schéma 9 ne la lit pas, attend et n'envoie rien (fiche 329) : Alice ne peut pas la
# voir. Les coordonnées sont celles d'un écran de 1920 × 1080 et du document d'accueil.
set -u
D=$1
BOB_EXE=$2
SENS=${3:-bob-partage}
RELAIS=${4:-http://127.0.0.1:8787}
ICI=$(cd "$(dirname "$0")" && pwd)
P=$ICI/../../pilote/piloter.sh
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-alice bash "$P" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-bob bash "$P" "$@"; }

A demarrer "$D/alice" "$D/alice-sortie" GLUCOSE_RELAIS="$RELAIS"
B demarrer "$D/bob" "$D/bob-sortie" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_EXE="$BOB_EXE"
sleep 18
# Le premier ordre du pointeur n'arrive pas (fiche 299) : un mouvement chacun avant tout.
A aller 100 600; B aller 100 600; sleep 0.5
palette() { local qui=$1; shift; $qui ctrlmaj p; sleep 1; $qui taper "$1"; sleep 0.8; $qui touche Return; }
# Partager : « Partager ce canevas » est le premier bouton ; « Ton nom et ta couleur » : Garder.
partager() { local qui=$1; palette $qui collaborer; sleep 1.5; $qui touche Return; sleep 2; $qui touche Return; sleep 3
  $qui capture "$D/1-$2-partage.png"; $qui presse-lire > "$D/code.txt"; $qui touche Escape; }
# Rejoindre : « Rejoindre… » se clique chez Bob (Tab ne le sélectionne pas dans la bêta 6), se prend par
# Tab chez Alice (sa fenêtre Collaborer n'a pas les mêmes boutons) ; Garder ; Rejoindre.
rejoindre() { local qui=$1; $qui presse-ecrire "$(cat "$D/code.txt")"
  palette $qui collaborer; sleep 1.5
  if [ $qui = A ]; then A touche Tab; sleep 0.3; A touche Return; else B clic 960 569; fi; sleep 2; $qui capture "$D/2-$2-a.png"
  $qui touche Return; sleep 2; $qui capture "$D/2-$2-b.png"; $qui touche Return; sleep 10
  $qui capture "$D/2-$2-c.png"; $qui touche Escape; }

if [ "$SENS" = alice-partage ]; then partager A alice; rejoindre B bob
else partager B bob; rejoindre A alice; fi
echo "code : $(cut -c1-22 "$D/code.txt")…"
# Bob bouge : un curseur, une lettre de lui (une bêta 6 ne dit rien d'autre quand elle ne fait rien).
B aller 700 700; sleep 0.5; B aller 760 720; sleep 2
A capture "$D/2-alice-voit-bob.png"
# 3. Alice pose un texte libre et sort de la frappe (un Échap) : le message vient là, et tombe au premier
# appui qui suit (fiche 327 § 6) — on le capture avant, puis après ce second Échap.
A touche t; sleep 0.4; A clic 1790 250; sleep 1; A taper Alice; A touche Escape; sleep 3
A capture "$D/3-alice.png"; B capture "$D/3-bob.png"
A touche Escape; sleep 1; A capture "$D/3-alice-apres-un-appui.png"
# 4. Un second texte : le message ne revient pas (une fois par séance).
A touche t; sleep 0.4; A clic 1300 800; sleep 1; A taper A2; A touche Escape; sleep 3
A capture "$D/4-alice.png"; B capture "$D/4-bob.png"

A arreter; B arreter
echo "fini : regarder chaque image de $D"
