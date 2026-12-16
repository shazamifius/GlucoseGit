#!/usr/bin/env bash
# **L'essai du 🐞 149** (fiche 384) : le vrai Glucose hors écran, le long couloir — trois flèches
# au-dessus d'un bloc haut, dont « vers-v » arrive loin en bas, seule à l'écran de près. Les
# flèches naissent pendant que la caméra est déjà de près : ses voisines ne sont jamais montrées.
# Capture ; puis tout cadrer (les voisines vues) ; puis le même chemin vers le même gros plan, et
# capture. Le verdict : les deux gros plans identiques au pixel près (`cmp`). Avec le binaire
# d'avant le fond, ils doivent différer — sinon l'essai est aveugle.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_fond_149.sh <dossier>
#
# Les places sont celles d'un écran de 1920 × 1080 (le pilote) et d'un Glucose neuf.
set -u
D=$1
P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
rm -rf "$D"; mkdir -p "$D"
G() { PILOTE_ETAT=/tmp/glucose-pilote-149 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 1; G taper "$1"; sleep 0.8; G touche Return; }
# Le même gros plan, toujours par le même chemin : tout cadrer, « Vers V » choisie d'un clic, puis
# la touche F, qui la cadre — une caméra calculée sur sa boîte, que la molette ne rejoue pas au
# pixel près (le premier jet, molette au même point : deux zooms différents).
# Deux coins fixent le cadrage : les flèches posées ensuite ne l'élargissent pas.
gros_plan() {
  palette "Tout cadrer"; sleep 3
  local p; p=$(G viser 2400 1500 160 60 centre | tail -1)
  G clic $p; sleep 1; G touche f; sleep 3
}

G demarrer "$D/maison" "$D/sortie" GLUCOSE_PERF=1
sleep 18
(G porte poser-texte id=s texte="Source" x=0 y=200 largeur=160 >/dev/null 2>&1 &)
sleep 3; G clic 960 604; sleep 3
G porte poser-texte id=s texte="Source" x=0 y=200 largeur=160 >/dev/null
G porte poser-texte id=t texte="Vers T" x=2400 y=100 largeur=160 >/dev/null
G porte poser-texte id=u texte="Vers U" x=2400 y=240 largeur=160 >/dev/null
G porte poser-texte id=v texte="Vers V" x=2400 y=1500 largeur=160 >/dev/null
O=$(printf 'Obstacle %.0s' $(seq 1 120))
G porte poser-texte id=o texte="$O" x=1000 y=0 largeur=120 >/dev/null
G porte poser-texte id=coin1 texte="Coin" x=-600 y=-800 largeur=160 >/dev/null
G porte poser-texte id=coin2 texte="Coin" x=3000 y=2600 largeur=160 >/dev/null
sleep 1
G capture "$D/0-sans-fleches.png"
# Le gros plan sur l'arrivée de « vers-v », avant que les flèches existent.
gros_plan
for c in t u v; do G porte relier id="vers-$c" source=s cible=$c >/dev/null; done
sleep 4
G capture "$D/1-de-pres-jamais-vues.png"
palette "Tout cadrer"; sleep 4
G capture "$D/2-tout.png"
gros_plan
G capture "$D/3-de-pres-apres-les-avoir-vues.png"
G arreter
if cmp -s "$D/1-de-pres-jamais-vues.png" "$D/3-de-pres-apres-les-avoir-vues.png"; then
  echo "IDENTIQUES : le gros plan ne dépend pas de ce qu'on a vu"
else
  echo "DIFFÉRENTS : $D/1-de-pres-jamais-vues.png et 3-de-pres-apres-les-avoir-vues.png"
fi
