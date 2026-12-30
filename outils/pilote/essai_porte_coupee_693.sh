#!/usr/bin/env bash
# **Une IA de la porte dont la connexion se coupe en plein rangement** (fiche 693, § 1) : le rangement se pose entier, d'un geste qu'un seul
# Ctrl+Z rend, ou pas du tout, et rien de ce qu'elle avait déjà fait ne se défait. La porte de cette machine ne voit pas la coupure avant
# d'avoir répondu : ce qui était demandé se fait (cinq fois sur cinq, le 31/12). Celle d'internet la voit, et ne pose rien.
#
#   GLUCOSE_EXE=<binaire> [NOEUDS=3000] bash outils/pilote/essai_porte_coupee_693.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh; N=${NOEUDS:-3000}
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
python3 -I - "$D" "$N" <<'P'
import json, random, sys
random.seed(693); n = int(sys.argv[2])
json.dump({"nodes": [dict(id="tout", type="group", x=-400, y=-400, width=41000, height=41000, label="Tout")] + [dict(id=f"n{i}", type="text", x=random.randrange(0, 40000), y=random.randrange(0, 40000), width=250, height=60, text=f"note {i}")
                     for i in range(n)],
           # Une seule discussion : « Ranger » n'en voit une que si deux mains s'y répondent, et le mot de l'IA, plus bas, est la seconde.
           "edges": [dict(id=f"r{i}", fromNode=f"n{i}", toNode=f"n{i - 1}", label="réponse") for i in range(1, n)]}, open(sys.argv[1] + "/Semis.canvas", "w"))
P
p() { PILOTE_ETAT="$D/etat" bash "$P" "$@"; }
trap 'p arreter > /dev/null 2>&1' EXIT
p demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$EXE" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > "$D/dem.txt" 2>&1; sleep 5
p ctrlmaj p; sleep 0.8; p taper "importer un document"; sleep 0.7; p touche Return; sleep 1.2; p ctrl a; p taper "$D/Semis.canvas"; sleep 0.4; p touche Return; sleep 3
timeout 4 env PILOTE_ETAT="$D/etat" bash "$P" porte lire > /dev/null 2>&1 || { p touche Tab; sleep 0.2; p touche Return; sleep 1; }   # Autoriser
places() { p porte lire niveau=sommaire > "$D/lu.json" 2>/dev/null; python3 -I -c '
import json, sys
for n in sorted(json.load(open(sys.argv[1]))["noeuds"], key=lambda n: n["id"]): print(n["id"], *(n["boite"][c] for c in ("x", "y")))' "$D/lu.json" > "$D/$1"; }
p porte poser-texte id=garde x=-390 y=-390 "déjà posé" > "$D/garde.txt" 2>&1
places avant; P0=$(python3 -I -c 'import json, sys; print(next(n["id"] for n in json.load(open(sys.argv[1]))["noeuds"] if n.get("debut") == "note 0"))' "$D/lu.json")
p porte relier source=garde cible="$P0" texte=réponse >> "$D/garde.txt" 2>&1   # ce que « Répondre » écrit
places avant; M=$(python3 -I -c 'import json, sys; print(next(n["id"] for n in json.load(open(sys.argv[1]))["noeuds"] if n["sorte"] == "membrane"))' "$D/lu.json")
juge "$(grep -q '^garde ' "$D/avant" && [ "$(wc -l < "$D/avant")" -gt "$N" ] && echo oui)" "$(wc -l < "$D/avant") nœuds, dont celui que l'IA vient de poser"
# L'appel part sur la prise même du pilote, et se coupe à l'instant voulu : un programme tué par son nom l'était dix fois trop tard.
PRISE=$(cat "$D/etat/compo")/glucose-agents.sock; [ -S "$PRISE" ] || { echo "pas de prise du pilote : $PRISE"; exit 2; }
ranger() { python3 -I -c '
import json, socket, sys, time
prise, dans, coupe = sys.argv[1], sys.argv[2], float(sys.argv[3])
s = socket.socket(socket.AF_UNIX); s.connect(prise); f = s.makefile("rw")
def dit(o): f.write(json.dumps({"jsonrpc": "2.0", **o}) + "\n"); f.flush()
dit({"id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "le terminal", "version": "1"}}}); f.readline()
dit({"method": "notifications/initialized"})
t = time.monotonic(); dit({"id": 2, "method": "tools/call", "params": {"name": "glucose_mettre_en_ordre", "arguments": {"dans": dans}}})
s.settimeout(coupe / 1000 if coupe else 60)
try: r = f.readline(); print(round((time.monotonic() - t) * 1000), r[:300], file=sys.stderr if coupe else sys.stdout)
except TimeoutError: s.shutdown(socket.SHUT_RDWR); s.close(); print("coupe")' "$PRISE" "$M" "$1"; }
ranger 0 > "$D/entier.txt" 2>&1; d=$(cut -d' ' -f1 "$D/entier.txt"); places range
juge "$(! cmp -s "$D/avant" "$D/range" && echo oui)" "sans coupure, il range ($d ms)"
p aller 900 500; p ctrl z; sleep 0.8; places rendu; juge "$(cmp -s "$D/avant" "$D/rendu" && echo oui)" "un seul Ctrl+Z le rend"
coupes=0; poses=0
for part in 10 30 50 70 90; do
  ranger $((d * part / 100 + 1)) > "$D/coupe$part.txt" 2>&1
  if grep -q '^coupe$' "$D/coupe$part.txt"; then coupes=$((coupes + 1)); else echo "     à $part % : il avait déjà répondu"; fi
  sleep 0.8; places "apres$part"
  if cmp -s "$D/range" "$D/apres$part"; then poses=$((poses + 1)); p ctrl z; sleep 0.8; places "apres$part"; fi
  juge "$(cmp -s "$D/avant" "$D/apres$part" && echo oui)" "coupé à $part % : rangé d'un seul geste qu'un Ctrl+Z rend, ou rien ; jamais à moitié"
done
juge "$([ $coupes -gt 0 ] && echo oui)" "$coupes coupures pendant le calcul ; $poses rangements posés quand même"
p porte poser-texte id=ensuite x=-3000 y=-2800 "après" > /dev/null 2>&1; places fin
juge "$(grep -q '^ensuite ' "$D/fin" && grep -q '^garde ' "$D/fin" && echo oui)" "la porte répond encore, et garde ce qui était posé"
p capture "$D/fin.png" moitie; grep -h panicked "$D/sortie/sortie.txt" | head -3; exit $faux
