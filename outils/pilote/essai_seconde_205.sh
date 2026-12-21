#!/usr/bin/env bash
# **Deux lancements, un dossier** (🐞 205, fiche 443) : au pilote, sur un document neuf, jamais le sien.
# Le second doit finir seul, le dire, et ne rien écrire ; la première fenêtre garde son document.
#   bash outils/pilote/essai_seconde_205.sh <capture.png> [binaire]
set -u
ici=$(cd "$(dirname "$0")" && pwd); racine=$(cd "$ici/../.." && pwd); P=$ici/piloter.sh
png=$1; exe=${2:-$racine/target/release/glucose-desktop}
d=$(mktemp -d /tmp/gp.seconde.XXXX); export PILOTE_ETAT=$d/etat
trap 'bash "$P" arreter >/dev/null 2>&1; rm -rf "$d"' EXIT
etat=$d/maison/state/glucose
mkdir -p "$etat/brouillons" "$d/docs"
printf '%s' "$d/docs/carnet.glucose" > "$etat/brouillons/dernier-document.txt"
cp "${DOC:?DOC=<un document à copier>}" "$d/docs/carnet.glucose"
bash "$P" demarrer "$d/maison" "$d/sortie" GLUCOSE_EXE="$exe" >/dev/null 2>&1
for _ in $(seq 40); do [ -n "$(ls "$etat/attention" 2>/dev/null)" ] && break; sleep 0.5; done
sleep 3
c=$(cat "$PILOTE_ETAT/compo")
photo() { (cd "$d/maison" && find . -type f | sort | grep -v '/cache/'); cat "$etat/brouillons/dernier-document.txt"; }
second() { # second [document] : le même programme, le même dossier
  (cd "$racine" && timeout 20 nix develop "$racine" --no-write-lock-file -c env -u DISPLAY -u NIRI_SOCKET \
    HOME="$d/maison" XDG_RUNTIME_DIR="$c" WAYLAND_DISPLAY="$(cat "$PILOTE_ETAT/prise")" XDG_DATA_HOME="$d/maison/data" \
    XDG_STATE_HOME="$d/maison/state" XDG_CONFIG_HOME="$d/maison/config" XDG_CACHE_HOME="$d/maison/cache" \
    GLUCOSE_MISE_A_JOUR=non "$exe" "$@" 2>&1); }
echec=0
for cas in "" "$d/docs/carnet.glucose"; do
  avant=$(photo); dit=$(second ${cas:+"$cas"}); code=$?; apres=$(photo)
  if [ $code -eq 0 ] && grep -q "déjà ouvert" <<< "$dit" && [ "$avant" = "$apres" ]; then echo "ok   second lancement (${cas:-sans argument})"
  else echo "ÉCHEC (${cas:-sans argument}) code $code : $(tail -3 <<< "$dit")"; diff <(echo "$avant") <(echo "$apres"); echec=1; fi
done
bash "$P" capture "$png"
exit $echec
