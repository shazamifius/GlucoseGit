#!/usr/bin/env bash
# **La scène témoin** (fiche 322 § 4) : « aucun changement visible » se prouve par deux captures
# identiques au bit près, d'un binaire à l'autre. Une maison neuve (`/tmp/gp.temoin.*`) dont le
# brouillon est une COPIE du document de travail (jamais son dossier Glucose), trois nœuds posés par
# la porte, une capture d'ensemble à 20 s, puis une capture zoomée de 8 crans (des textes lisibles).
#
#   bash outils/pilote/scene_temoin.sh <binaire> <capture.png> [document.glucose]
#        → <capture.png> et <capture>-zoom.png ; la maison est retirée en sortant.
#
# **Jouer « avant » deux fois** : sans cela, deux captures égales ne disent rien (la scène doit être
# reproductible). Et regarder une capture : sur une maison sans document, la porte attendait
# l'autorisation de l'agent, et trois captures égales ne montraient que l'accueil. Les binaires se
# construisent hors du dépôt (`CARGO_TARGET_DIR=~/.cache/glucose-pilote`), et `touch` sur les
# fichiers changés avant « après » : Cargo juge à la date, et deux arbres partagent l'empreinte.
set -u
ici=$(cd "$(dirname "$0")" && pwd)
P=$ici/piloter.sh
exe=$1; png=$2; doc=${3:-$ici/../../GLUCOSE PROJET.glucose}
[ -x "$exe" ] && [ -f "$doc" ] || { echo "usage : scene_temoin.sh <binaire> <capture.png> [document.glucose]" >&2; exit 2; }
d=$(mktemp -d /tmp/gp.temoin.XXXX)
trap 'bash "$P" arreter >/dev/null 2>&1; rm -rf "$d"' EXIT
export PILOTE_ETAT=$d/etat
mkdir -p "$d/maison/state/glucose/brouillons" && cp "$doc" "$d/maison/state/glucose/brouillons/temoin.glucose"
bash "$P" demarrer "$d/maison" "$d/sortie" GLUCOSE_EXE="$exe" >/dev/null 2>&1
sleep 6
bash "$P" porte poser-membrane id=m1 titre="Membrane témoin" x=100 y=100 largeur=700 hauteur=420 >/dev/null 2>&1
bash "$P" porte poser-texte id=t1 texte="**Un titre** et du texte, avec \$x^2 + 1\$." dans=m1 >/dev/null 2>&1
bash "$P" porte poser-texte id=t2 texte="Un deuxième texte, assez long pour revenir à la ligne une ou deux fois dans sa boîte." dans=m1 >/dev/null 2>&1
bash "$P" porte poser-texte id=t3 texte="Un post-it" post_it=true x=1000 y=200 >/dev/null 2>&1
bash "$P" porte relier source=t2 cible=t3 >/dev/null 2>&1
bash "$P" aller 1800 1000 >/dev/null 2>&1
sleep 20
bash "$P" capture "$png" >/dev/null 2>&1
bash "$P" aller 1340 470 >/dev/null 2>&1
bash "$P" molette -8 800 >/dev/null 2>&1
sleep 10
bash "$P" capture "${png%.png}-zoom.png" >/dev/null 2>&1
sha256sum "$png" "${png%.png}-zoom.png"
