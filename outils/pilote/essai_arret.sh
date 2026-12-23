#!/usr/bin/env bash
# L'épreuve de `piloter.sh arreter` (10/12) : un « Glucose » qui ignore SIGTERM doit être mort
# après `arreter` (cinq instances restées vivantes avaient faussé une mesure) ; et `demarrer` refuse de partir
# tant qu'un pilote d'avant vit. Sabotage attendu : retirer `tuer_vivants "$c"` de `arreter` (ou son SIGKILL)
# fait tomber le premier cas. Puis deux pilotes que personne n'arrête : l'un dont `demarrer` est coupé net, l'autre dont
# le Glucose s'en va. Sabotage attendu : retirer la ligne `setsid` de `demarrer`.
# Usage : essai_arret.sh   (~30 s)
set -u
ici=$(cd "$(dirname "$0")" && pwd); t=$(mktemp -d /tmp/gp.essai-arret.XXXXXX); echec=0
export PILOTE_ETAT="$t/etat"
printf '#!/usr/bin/env bash\ntrap "" TERM\nwhile :; do sleep 1; done\n' > "$t/sourd.sh"; chmod +x "$t/sourd.sh"
mkdir -p "$t/m/state/glucose/brouillons" "$t/s"
bash "$ici/piloter.sh" demarrer "$t/m" "$t/s" GLUCOSE_EXE="$t/sourd.sh" >/dev/null 2>&1
c=$(cat "$PILOTE_ETAT/compo")
for _ in $(seq 60); do pgrep -f "^(/[^ ]*/)?bash $t/sourd[.]sh" >/dev/null && break; sleep 0.5; done
pgrep -f "^(/[^ ]*/)?bash $t/sourd[.]sh" >/dev/null && echo "ok   le faux Glucose sourd tourne" || { echo "ÉCHEC le faux Glucose n'a pas démarré"; echec=1; }
if bash "$ici/piloter.sh" demarrer "$t/m" "$t/s" GLUCOSE_EXE="$t/sourd.sh" >/dev/null 2>&1; then
  echo "ÉCHEC demarrer a empilé un second pilote"; echec=1; else echo "ok   demarrer refuse tant qu'un pilote vit"; fi
bash "$ici/piloter.sh" arreter >/dev/null 2>"$t/arret.err"; cat "$t/arret.err" >&2
if pgrep -f "^(/[^ ]*/)?bash $t/sourd[.]sh" >/dev/null; then echo "ÉCHEC un binaire sourd à SIGTERM vit encore après arreter"; echec=1; pkill -9 -f "^(/[^ ]*/)?bash $t/sourd[.]sh"
else echo "ok   le binaire sourd à SIGTERM est mort après arreter"; fi
[ -e "$c" ] && { echo "ÉCHEC le dossier $c reste"; echec=1; }
vide() { for _ in $(seq 40); do [ -e "$1" ] || return 0; sleep 0.5; done; return 1; } # vide <dossier> : parti en 20 s
# Coupé net, dès que son compositeur vit.
export PILOTE_ETAT="$t/coupe"
bash "$ici/piloter.sh" demarrer "$t/m" "$t/s" GLUCOSE_EXE="$t/sourd.sh" >/dev/null 2>&1 & lance=$!; disown
for _ in $(seq 200); do [ -s "$PILOTE_ETAT/sway.pid" ] && break; sleep 0.05; done
kill -9 "$lance"; c=$(cat "$PILOTE_ETAT/compo")
pgrep -f "sway -c $c/" >/dev/null && echo "ok   le compositeur survit à la coupure" || { echo "ÉCHEC le compositeur est mort avec la commande : ce cas ne prouve rien"; echec=1; }
vide "$c" && echo "ok   puis il finit seul" || { echo "ÉCHEC coupé, demarrer laisse son compositeur : $c"; echec=1; pkill -f "sway -c $c/"; }
# Un Glucose qui s'en va de lui-même.
export PILOTE_ETAT="$t/parti"; printf '#!/usr/bin/env bash\nsleep 1\n' > "$t/bref.sh"; chmod +x "$t/bref.sh"
bash "$ici/piloter.sh" demarrer "$t/m" "$t/s" GLUCOSE_EXE="$t/bref.sh" >/dev/null 2>&1; c=$(cat "$PILOTE_ETAT/compo")
vide "$c" && echo "ok   le compositeur finit avec son Glucose" || { echo "ÉCHEC le compositeur survit à son Glucose : $c"; echec=1; pkill -f "sway -c $c/"; }
[ "${DEBUG:-}" ] && pgrep -af "sourd[.]sh" | cut -c1-140
rm -rf "$t"; exit $echec
