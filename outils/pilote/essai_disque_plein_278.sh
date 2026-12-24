#!/usr/bin/env bash
# **Un vrai petit disque, plein, pendant qu'on écrit** (🐞 278, fiche 530 § 8) : 3 Mo de `tmpfs`, sans `sudo`, dans un espace à
# soi (`unshare`). Un document y vit, le dossier de Glucose est ailleurs. On le remplit, on écrit trois textes, puis :
#   `vider` : on libère la place ; tout doit s'écrire sans un geste de plus, et le témoin se taire.
#   `tuer`  : Glucose est tué net (SIGKILL), puis on libère la place ; rouvert, rien ne doit manquer.
#   `encore`: tué net, et rouvert le disque toujours plein : le document se montre et ne s'écrit pas ; la place faite, tout revient.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_disque_plein_278.sh <dossier> vider|tuer|encore
#
# Regarder `plein.png` (le témoin rouge) et `apres.png`.
set -u
if [ "${DEDANS:-}" != oui ]; then DEDANS=oui exec unshare -rm bash "$0" "$@"; fi
D=$1; MODE=$2; ICI=$(cd "$(dirname "$0")" && pwd)
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D/petit"; mount -t tmpfs -o size=3m petit "$D/petit" || exit 1
A() { PILOTE_ETAT=/tmp/glucose-pilote-plein-$MODE bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 30); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-plein-$MODE/compo") && [ -S "$c/glucose-agents.sock" ] && A porte lire >/dev/null 2>&1; }
lit() { A porte lire cherche="$1" 2>/dev/null | grep -q "\"passage\"[^}]*$1"; }
demarrer() { A demarrer "$D/a" "$D/$1" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; attendre vit >/dev/null; }
glucose() { local p; for p in $(pgrep -f glucose-desktop) $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  cat "/proc/$p/environ" 2>/dev/null | tr "\0" "\n" | grep -qx "HOME=$D/a" && echo "$p"; done | sort -u; }
DOC=$D/petit/plein.glucose
ecrit() { grep -aqs "$1" "$DOC"; }
trap 'A arreter' EXIT

# L'accord des agents se retient par document : il en naît d'abord un.
A demarrer "$D/a" "$D/a0" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; sleep 4
A touche t; sleep 0.4; A clic 1790 250; sleep 0.8; A taper ne; A touche Escape; sleep 0.4; A touche Escape; sleep 2; A arreter
demarrer a1; sleep 1
A presse-ecrire "$DOC"; A ctrl s; sleep 2; A ctrl a; A ctrl v; sleep 0.5; A touche Return; sleep 1.5
A porte poser-texte avant >/dev/null; juge "$(attendre ecrit avant)" "le document vit sur le petit disque"

head -c 10M /dev/zero > "$D/petit/bouchon" 2>/dev/null
# Des textes de plusieurs blocs : le dernier bloc d'un fichier a parfois encore de la place.
long() { printf '%s ' "$1"; head -c 9000 /dev/urandom | base64 -w 0; }
for t in refusun refusdeux refustrois; do A porte poser-texte "$(long $t)" >/dev/null; sleep 0.5; done
sleep 1; A capture "$D/plein.png"
ecrit refustrois && juge non "le disque est vraiment plein" || juge oui "le disque est vraiment plein"
if [ "$MODE" = encore ]; then
  kill -KILL $(glucose); sleep 1; A arreter; demarrer a1b; sleep 1; A capture "$D/encore.png"
  juge "$(attendre lit avant)" "rouvert, le disque toujours plein : le document se montre"
  lit refusun && juge non "sans ce qui attend" || juge oui "sans ce qui attend"
  A arreter; rm "$D/petit/bouchon"; demarrer a2; sleep 1; A capture "$D/apres.png"
elif [ "$MODE" = tuer ]; then
  kill -KILL $(glucose); sleep 1; A arreter; rm "$D/petit/bouchon"; demarrer a2; sleep 1; A capture "$D/apres.png"
else
  rm "$D/petit/bouchon"; juge "$(attendre ecrit refustrois)" "la place revenue, tout s'écrit sans un geste"
  sleep 1; A capture "$D/apres.png"
  # Le fichier seul doit suffire : rien ne vient du dossier de Glucose.
  kill -KILL $(glucose); sleep 1; A arreter; rm -f "$D"/a/state/glucose/brouillons/*.attente; demarrer a2; sleep 1
fi
for t in avant refusun refusdeux refustrois; do juge "$(attendre lit $t)" "rouvert, « $t » est là"; done
exit $faux
