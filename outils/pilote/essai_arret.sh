#!/usr/bin/env bash
# L'épreuve de `piloter.sh arreter` (10/12, ordre du chef) : un « Glucose » qui ignore SIGTERM doit être mort
# après `arreter` (cinq instances restées vivantes avaient faussé une mesure) ; et `demarrer` refuse de partir
# tant qu'un pilote d'avant vit. Sabotage attendu : retirer `tuer_vivants "$c"` de `arreter` (ou son SIGKILL)
# fait tomber le premier cas. Usage : essai_arret.sh   (~20 s)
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
[ "${DEBUG:-}" ] && pgrep -af "sourd[.]sh" | cut -c1-140
rm -rf "$t"; exit $echec
