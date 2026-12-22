#!/usr/bin/env bash
# **Deux lancements, un dossier** (🐞 205, fiche 443 ; 208, 209, 210, fiche 446) : au pilote, par le
# vrai lanceur (`outils/glucose.sh`), jamais sur le sien.
# Le second finit seul, le dit, n'écrit rien, et le journal de la première fenêtre reste entier ; le
# service attend sans frapper, et s'ouvre quand elle meurt ; figée, on n'attend pas sans fin.
#   DOC=<un document à copier, ou rien : une fenêtre vierge> bash outils/pilote/essai_seconde_205.sh <capture.png> [binaire]
set -u
ici=$(cd "$(dirname "$0")" && pwd); racine=$(cd "$ici/../.." && pwd); P=$ici/piloter.sh
png=$1; exe=${2:-$racine/target/release/glucose-desktop}
d=$(mktemp -d /tmp/gp.seconde.XXXX); export PILOTE_ETAT=$d/etat
service=
trap '[ -n "$service" ] && kill "$service" 2>/dev/null; bash "$P" arreter >/dev/null 2>&1; rm -rf "$d"' EXIT
etat=$d/maison/state/glucose; journal=$d/maison/sortie-glucose.txt
mkdir -p "$etat/brouillons" "$d/docs" "$d/maison/.local/share"
ln -s "$HOME/.local/share/glucose-depot" "$d/maison/.local/share/glucose-depot"
ln -s "$HOME/Projets" "$d/maison/Projets"
doc=
if [ -n "${DOC:-}" ]; then
  doc=$d/docs/carnet.glucose; cp "$DOC" "$doc"
  printf '%s' "$doc" > "$etat/brouillons/dernier-document.txt"
fi
bash "$P" demarrer "$d/maison" "$d/sortie" GLUCOSE_EXE="$exe" >/dev/null 2>&1
attendre() { # attendre <secondes> <commande…>
  local n=$(($1 * 5)); shift
  for _ in $(seq "$n"); do "$@" >/dev/null 2>&1 && return 0; sleep 0.2; done; return 1
}
porte_ouverte() { [ -n "$(ls "$etat/attention" 2>/dev/null)" ]; }
attendre 20 porte_ouverte || { echo "ÉCHEC : la première fenêtre ne s'ouvre pas"; exit 1; }
sleep 2
c=$(cat "$PILOTE_ETAT/compo")
echo "le journal de la première" > "$journal"
photo() { (cd "$d/maison" && find . -type f | sort | grep -v '/cache/'); cat "$etat/brouillons/dernier-document.txt" "$journal" 2>/dev/null; }
lanceur() { # le lanceur de `glucose`, dans la maison et le compositeur du pilote
  exec env -u DISPLAY -u NIRI_SOCKET HOME="$d/maison" XDG_RUNTIME_DIR="$c" WAYLAND_DISPLAY="$(cat "$PILOTE_ETAT/prise")" \
    XDG_DATA_HOME="$d/maison/data" XDG_STATE_HOME="$d/maison/state" XDG_CONFIG_HOME="$d/maison/config" \
    XDG_CACHE_HOME="$d/maison/cache" GLUCOSE_MISE_A_JOUR=non GLUCOSE_EXE="$exe" \
    timeout "$1" bash "$racine/outils/glucose.sh" "${@:2}" 2>&1
}
premiere() { # le pid de la première fenêtre
  for p in $(pgrep -f "^$exe"); do
    [ "$p" != "${service:-0}" ] && tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "XDG_RUNTIME_DIR=$c" && echo "$p" && return
  done
}
echec=0
dire() { if [ "$1" -eq 0 ]; then echo "ok    $2"; else echo "ÉCHEC $2"; echec=1; fi; }

for cas in "" ${doc:+"$doc"}; do
  avant=$(photo); dit=$(lanceur 20 ${cas:+"$cas"}); code=$?; apres=$(photo)
  [ $code -eq 0 ] && grep -q "déjà ouvert" <<< "$dit" && [ "$avant" = "$apres" ]
  dire $? "le second rend la main, sans rien toucher (${cas:-sans argument})"
done
bash "$P" capture "$png"

un=$(premiere); echo "      la première : $un"
[ -n "$un" ] || { echo "ÉCHEC : la première fenêtre est introuvable"; exit 1; }
kill -STOP "$un"
debut=$(date +%s%N)
HOME=$d/maison XDG_STATE_HOME=$d/maison/state XDG_RUNTIME_DIR=$c LD_LIBRARY_PATH=${LD_LIBRARY_PATH:-} \
  timeout 20 "$exe" --rendre-la-main; code=$?
ms=$((($(date +%s%N) - debut) / 1000000)); kill -CONT "$un"
[ $code -eq 1 ] && [ $ms -ge 4900 ] && [ $ms -lt 7000 ]; dire $? "figée : il faut ouvrir, dit après $ms ms (code $code)"

lanceur 60 --toujours-ouvert & service=$!
sleep 4; [ "$(cat "$journal")" = "le journal de la première" ] && kill -0 "$service"
dire $? "le service attend, le journal reste entier"
kill -KILL "$un"
attendre 20 grep -q "chronique de cette session" "$journal"; dire $? "la première tuée, le service ouvre sa fenêtre"
exit $echec
