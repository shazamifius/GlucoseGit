#!/usr/bin/env bash
# **Regarder un onglet supprimé dans la Time Machine** (🐞 404) : un vrai Glucose, à la souris.
# Un onglet « Perdu » porte un texte ; il est supprimé. On remonte d'un geste, on clique l'onglet, on lit le texte, on revient sans
# restaurer : on est sur l'onglet d'avant, et l'histoire n'a pas un geste de plus. Puis on remonte, on le regarde, et on le restaure.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_passe_404.sh <dossier neuf>
#
# Trente secondes. Regarder `passe.png` (le texte se lit), `present.png` (l'onglet d'avant), `restaure.png`. 1920 × 1080.
set -u
D=$(realpath -m "$1"); ICI=$(cd "$(dirname "$0")" && pwd); [ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D"; export GLUCOSE_EXE PILOTE_ETAT=/tmp/glucose-pilote-404
P() { bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
gestes() { P porte histoire nombre=200 | python3 -I -c 'import json,sys; print(len(json.load(sys.stdin)["gestes"]))'; }
onglets() { P porte lire niveau=plan | python3 -I -c 'import json,sys; print(*(t["nom"] for t in json.load(sys.stdin)["tableaux"]))'; }
trap 'P arreter' EXIT
P demarrer "$D/maison" "$D/sortie" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1; sleep 4
P aller 100 700; P porte lire > /dev/null 2>&1; sleep 1; P touche Tab; sleep 0.2; P touche Return; sleep 1   # la question de la porte : Autoriser
P porte ouvrir-tableau nom=Perdu > "$D/perdu.json"; T=$(grep -oE 'board-[A-Za-z0-9-]+' "$D/perdu.json" | head -1)
P porte poser-texte tableau="$T" id=mot x=700 y=300 texte="# motperdu" > /dev/null; sleep 0.5
P clic 184 61; sleep 0.8; P ctrl 0; sleep 0.5; P capture "$D/avant.png" moitie
juge "$(onglets | grep -q Perdu && echo oui || echo non)" "l'onglet est là"
P clic 215 61; sleep 1; P capture "$D/supprime.png" moitie
juge "$(onglets | grep -q Perdu && echo non || echo oui)" "l'onglet est supprimé"
n=$(gestes)
P ctrl h; sleep 1.2; P clic 217 153; sleep 1; P capture "$D/remonte.png" moitie
P clic 184 61; sleep 1; P capture "$D/passe.png" moitie
P ctrl h; sleep 1; P capture "$D/present.png" moitie
juge "$(onglets | grep -q Perdu && echo non || echo oui)" "revenu au présent, il n'y est toujours pas"
juge "$([ "$(gestes)" = "$n" ] && echo oui || echo non)" "l'histoire n'a pas un geste de plus ($n, puis $(gestes))"
P ctrl h; sleep 1.2; P clic 217 153; sleep 1; P clic 184 61; sleep 0.8; P clic 220 186; sleep 1.5; P capture "$D/restaure.png" moitie
juge "$(onglets | grep -q Perdu && echo oui || echo non)" "restauré, il est revenu"
grep -h "panicked" "$D"/sortie/sortie.txt | head -5
exit $faux
