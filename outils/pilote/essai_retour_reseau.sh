#!/usr/bin/env bash
# **Écrire sans réseau, revenir** : deux vrais Glucose dans un canevas partagé. B perd le réseau, met une note devant, la
# glisse, écrit deux textes, et revient. Tout doit être chez les deux. Avant la 2.0.4-beta.27, les deux textes
# disparaissaient sans un mot. Puis B rouvre trois fois : il doit regarder au même endroit, et son signet y mener.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_retour_reseau.sh <dossier>
#
# Dans un canevas partagé, un agent ne lit que chez A, qui l'a ouvert ; ce que B voit se regarde.
# Lance et coupe lui-même un relais local (`npx wrangler dev`, `PORT`, 8791 par défaut : un autre port, et deux
# binaires s'essaient à la fois). Regarder `au-loin.png` et `retour.png`.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-8791}; N=/tmp/glucose-pilote-retour-$PORT; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=$N-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=$N-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
lit() { "$1" porte lire cherche="$2" 2>/dev/null | grep -q "\"passage\"[^}]*$2"; }
b_ecrit() { grep -aqs "$1" "$D"/b/state/glucose/brouillons/*.glucose; }
revenu() { grep -qs "canevas partagé : revenu" "$D/$1/sortie.txt"; }
dedans() { attendre vit B >/dev/null; attendre revenu "$1" >/dev/null; sleep 1; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
vit() { local c; c=$(cat "$N-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 >/dev/null; }
# Le SIGTERM de la relance, au seul Glucose de B ; puis son compositeur.
arreter_b() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/b" && kill -TERM "$p"; done; sleep 2; B arreter; }
# Le relais dans sa propre session : le couper ne touche que lui.
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --persist-to "$4"' \
    _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
  for _ in $(seq 60); do curl -s -m1 -o /dev/null "$RELAIS" && return; sleep 0.5; done; }
couper() { pkill -s "$(cat "$D/relais.pid")"; sleep 1.5; }
trap 'A arreter; B arreter; couper' EXIT
# Où est ce texte, au milieu, à l'écran de B.
ou() { local b; b=$(B porte lire | python3 -c '
import json, sys
for n in json.load(sys.stdin)["noeuds"]:
    if n.get("debut", "").strip() == sys.argv[1]:
        b = n["boite"]; print(b["x"], b["y"], b["largeur"], b["hauteur"]); break' "$1"); B viser $b centre | tail -1; }

relais
# L'accord des agents se retient par document : chacun en a d'abord un, né d'un texte.
naitre() { sleep 4; texte "$1" 1790 250 ne; sleep 2; "$1" arreter; }
demarrer A a0 & demarrer B b0 & wait %2 %3
naitre A & naitre B & wait %2 %3
demarrer A a1 & demarrer B b1 & wait %2 %3
attendre vit A >/dev/null; attendre vit B >/dev/null; sleep 2
A porte poser-texte devant > /dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3
code() { A presse-lire > "$D/code.txt" 2>/dev/null; [ -s "$D/code.txt" ]; }
[ "$(attendre code)" = oui ] || { A capture "$D/sans-code.png"; echo "NON  A n'a pas de code : rien n'est essayé"; exit 1; }
A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
# Son nom, le code, puis « Ne pas enregistrer » son document à lui.
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 5
B touche Escape; sleep 1; texte B 300 850 derriere
rejoint=$(attendre lit A derriere); juge "$rejoint" "B a rejoint : A lit ce qu'il écrit"
[ "$rejoint" = oui ] || { B capture "$D/pas-rejoint.png"; exit 1; }

arreter_b; couper; demarrer B b2; attendre vit B >/dev/null; sleep 3
read -r x y <<< "$(ou devant)"
B clic "$x" "$y"; sleep 0.6; B ctrl bracketright; sleep 0.8; B touche Escape; sleep 0.4
B aller "$x" "$y"; sleep 0.3; B presser; sleep 0.3; B glisser "$x" "$y" "$x" $((y + 260)) 500 60; sleep 0.9; B relacher; sleep 0.5; B touche Escape
texte B 900 850 auloin1; texte B 900 950 auloin2
juge "$(attendre b_ecrit auloin2)" "B écrit sans réseau"; B capture "$D/au-loin.png"
arreter_b; relais; demarrer B b3; dedans b3
B capture "$D/retour.png"
for t in auloin1 auloin2; do
  juge "$(attendre lit A $t)" "A reçoit $t"
done
grep -h "canevas partagé : revenu" "$D/b3/sortie.txt"

# **Où B regarde, et son signet, à la réouverture** : seul, puis après qu'un autre a écrit, puis après une note passée devant.
camera() { sleep 1.2; python3 - "$(cat $N-b/sortie)/sortie.txt" <<'P'
import re, sys
l = [x for x in open(sys.argv[1], errors="replace") if "vue_echelle_ppm=" in x][-1]
print(*(re.search(n + r"=(-?[\d.]+)", l)[1] for n in ("vue_x", "vue_y", "vue_echelle_ppm")))
P
}
ailleurs() { B aller 700 500; B molette "$1" 300; sleep 1.5; }
rouvrir() { arreter_b; demarrer B "$1"; dedans "$1"; }
# Le pilote recadre tout au démarrage : ici, c'est justement ce qu'on regarde.
export PILOTE_SCENARIO='1200 quitter\n'
B touche Escape; ailleurs 6; B ctrl 1; sleep 0.6; signet=$(camera); ailleurs -3; vue=$(camera)
i=4
for cas in "rien n'a changé" "A a écrit" "B a mis une note devant, sans réseau"; do
  case $cas in
  A*) arreter_b; A porte poser-texte "ecritpara" >/dev/null; sleep 1; demarrer B b$i; dedans b$i;;
  B*) arreter_b; couper; demarrer B b$i; attendre vit B >/dev/null; sleep 3; read -r x y <<< "$(ou devant)"
      B clic "$x" "$y"; sleep 0.6; B ctrl bracketright; sleep 1; B touche Escape; sleep 0.5; relais; i=$((i+1)); rouvrir b$i;;
  *) rouvrir b$i;;
  esac
  la=$(camera); juge "$([ "$la" = "$vue" ] && echo oui || echo non)" "$cas : B regarde au même endroit ($vue ; $la)"
  B capture "$D/vue-$i.png"; B touche 1; sleep 1.5
  la=$(camera); juge "$([ "$la" = "$signet" ] && echo oui || echo non)" "$cas : le signet 1 y mène ($signet ; $la)"
  ailleurs -3; vue=$(camera)
  grep -h "canevas partagé : revenu" "$D/b$i/sortie.txt"; i=$((i+1))
done
exit $faux
