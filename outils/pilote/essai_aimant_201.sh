#!/usr/bin/env bash
# **L'aimant tire vers le bas qu'on voit** (🐞 201, fiche 456) : la scène de `essai_montree_201.sh`, le mur
# retiré ; le long texte se glisse à la souris près d'un court. Là où l'aimant tire, plusieurs places de la main
# donnent la même place du texte : le script rend, pour chaque place visée, le bas obtenu.
#   [SENS=court] ABIMER=<abimer_un_document> DOC=<un document à copier> bash outils/pilote/essai_aimant_201.sh <dossier> <binaire> <bas> <pas>…
set -u
D=$1; exe=$2; bas=$3; shift 3; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
export PILOTE_ETAT=$D/etat
G() { bash "$P" "$@"; }
V() { python3 "$ici/viser.py" "$D/sortie/sortie.txt" "$1" "$2" 1 1 nw; }
boite() { G porte lire tableau=board-1 ids="$1" 2>&1 | grep -o '"boite":{[^}]*}' | head -1; }
bas_de() { boite "$1" | tr -d '"{}' | tr ',' '\n' | awk -F: '/^y:/{y=$2} /^boite:x/{} /hauteur/{h=$NF} END{printf "%.2f", y + h}'; }
sortir() {
  local a b depart; depart=$(V 0 0); a=$depart; G touche Escape
  for _ in $(seq 40); do sleep 0.5; b=$(V 0 0); [ "$b" != "$depart" ] && [ "$a" = "$b" ] && return; a=$b; done
  echo "la vue n'a pas bougé, ou bouge encore : l'essai ne vaut rien"; exit 1
}
trap 'G arreter >/dev/null 2>&1' EXIT
mkdir -p "$D/docs" "$D/maison/state/glucose/brouillons"
"$ABIMER" "$DOC" "$D/docs/a.glucose" mur >/dev/null && "$ABIMER" "$D/docs/a.glucose" "$D/docs/carnet.glucose" basse >/dev/null || exit 1
printf '%s' "$D/docs/carnet.glucose" > "$D/maison/state/glucose/brouillons/dernier-document.txt"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
for _ in $(seq 60); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 3
sortir
G porte retirer ids=mur tableau=board-1 > "$D/retirer.txt" 2>&1; sleep 1
# Dézoomer : le bas du texte entre dans l'écran.
G aller 1500 200; sleep 0.3; G molette 3 400; sleep 2.5
echo "le texte : $(boite basse) ; son bas à l'écran : $(V 0 "$bas")"
echo "écran : (0,150) $(V 0 150) ; (262,212) $(V 262 212)"
# Le long texte se glisse : son bas, à `vise` unités de celui d'un texte court posé plus bas. Avec `SENS=court`,
# l'inverse (🐞 215) : le court se glisse vers le bas du long, que seule la partie qui dépasse amène à sa hauteur.
glisse=basse; fixe=but; prise_x=-20; prise_y=218
[ "${SENS:-long}" = court ] && { glisse=but; fixe=basse; prise_x=310; prise_y=1026; }  # loin des poignées : choisi, il s'y agrandirait
G porte poser-texte id=but texte=but x=250 y=1000 tableau=board-1 > "$D/poser.txt" 2>&1; sleep 1.2
cible=$(bas_de "$fixe"); echo "le bas de $fixe : $cible"
for vise in "$@"; do
  depart=$(bas_de "$glisse")
  a=$(V $prise_x $prise_y); b=$(V $prise_x "$(awk -v c="$cible" -v v="$vise" -v d="$depart" -v p=$prise_y 'BEGIN{print p + c + v - d}')")
  G aller $a; sleep 0.2; G presser; sleep 0.2; G glisser $a $b 300 60; sleep 0.7
  [ "$vise" = "$1" ] && G capture "$D/tenu.png" "$(V -130 700 | tr ' ' ,) 500x260"
  G relacher; sleep 0.6
  echo "visé $(awk -v c="$cible" -v v="$vise" 'BEGIN{print c + v}') → bas $(bas_de "$glisse")"
  G ctrl z; sleep 0.8
done
