#!/usr/bin/env bash
# **Ce que coûte de glisser une membrane minimisée pleine** (🐞 381) : son contenu suit à chaque image. Une minimisée de mille
# textes, puis une minimisée dans une autre, et, si on donne un document, sa minimisée la plus pleine ; chacune va et vient deux
# secondes par son bord. Par geste : les images dessinées, les ratées, la médiane, le p99 et la pire, en millisecondes. Une mesure
# seule ne dit rien : jouer deux binaires en alternance, la machine au repos. La copie du document s'efface en sortant.
#   bash outils/pilote/mesure_glisser_minimisee.sh <binaire> [document.glucose] [retirer.json : les nœuds à en ôter d'abord]
set -u
exe=$1; ici=$(cd "$(dirname "$0")" && pwd); doc=${2:-}; oter=${3:-}
D=$(mktemp -d /tmp/gp.mesure.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
G() { bash "$ici/piloter.sh" "$@"; }
V() { python3 "$ici/viser.py" "$T" "$1" "$2" "$3" "$4" "$5"; }
trap 'G arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"
lancer() { G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1; sleep 5; G touche Escape; }
if [ -n "$doc" ]; then cp "$doc" "$D/maison/state/glucose/brouillons/mesure.glucose"; else
  lancer; G touche t; sleep 0.4; G clic 900 900; sleep 0.8; G taper x; G touche Escape; sleep 2; G arreter >/dev/null 2>&1; fi
lancer; (G porte lire niveau=plan > /dev/null 2>&1 &); sleep 2; G touche Tab; sleep 0.2; G touche Return; sleep 1
[ -n "$oter" ] && G porte retirer tableau=main "ids=$(cat "$oter")" > /dev/null 2>&1
boite() { G porte lire tableau=main ids="$1" 2>/dev/null | python3 -Ic 'import json,sys; b=json.load(sys.stdin)["noeuds"][0]["boite"]; print(b["x"],b["y"],b["largeur"],b["hauteur"])'; }
# va <nom> <id> <titre> : la recherche la choisit et y vole ; son bord la tire, deux secondes ; puis les images de ce temps.
va() {
  local nom=$1 id=$2 a b n m; G touche Escape; G ctrl f; sleep 0.8; G taper "$3"; sleep 1; G touche Return; sleep 1.5; G touche Escape; sleep 0.6
  G aller 700 1000; sleep 0.6; a=$(boite "$id"); set -- $(V $a nw | awk '{ print $1 + 60, $2 + 1 }')
  G aller "$1" "$2"; sleep 0.4; G presser; sleep 0.2; n=$(wc -l < "$T")
  for pas in "0 -90" "-90 40" "40 -120" "-120 10"; do set -- "$1" "$2" $pas; G glisser $(($1 + $3)) "$2" $(($1 + $4)) $(($2 + $4 / 9)) 500 125; sleep 0.53; done
  m=$(wc -l < "$T"); G relacher; sleep 0.8; b=$(boite "$id")
  [ "$a" != "$b" ] || { echo "$nom : elle n'a pas bougé, la mesure ne vaut rien"; return; }
  sed -n "$n,${m}p" "$T" | grep -a 'frame #' | grep -oaE 'total=[0-9.]+|tempo_ratee=[0-9.]+' | awk -F= -v nom="$nom" '
    /total/ { t[++n] = $2 + 0 } /ratee/ { r += $2 }
    END { for (i = 2; i <= n; i++) { v = t[i]; for (j = i - 1; j && t[j] > v; j--) t[j + 1] = t[j]; t[j + 1] = v }
          printf "%s : %d images, %d ratées, médiane %.2f, p99 %.2f, pire %.2f ms\n", nom, n, r, t[int((n + 1) / 2)], t[int(n * .99) + (n < 100)], t[n] }'
}
minimiser() { G touche Escape; G ctrl f; sleep 0.8; G taper "$1"; sleep 1; G touche Return; sleep 1.5; G ctrlmaj p; sleep 1; G taper "Entrer dans la membrane"; sleep 0.8; G touche Return; sleep 1.5
  G languette minimiser >/dev/null; sleep 0.4; G presser; G relacher; sleep 1; G porte poser-membrane tableau=main id="$2" largeur=900 hauteur=700 >/dev/null; G touche Escape; }
if [ -n "$doc" ]; then
  read -r id nom < <(G porte lire tableau=main niveau=complet | python3 -Ic '
import json, sys, collections
n = json.load(sys.stdin)["noeuds"]; c = collections.Counter(x.get("membrane") for x in n)
m = [x for x in n if x.get("minimisee") or x.get("mode") == "minimisee"]
x = max(m, key=lambda x: c[x["id"]]); print(x["id"], (x.get("texte") or x.get("titre") or "").split("\n")[0]); print(c[x["id"]], "nœuds dedans", file=sys.stderr)')
  va "la plus pleine du document" "$id" "$nom"; exit; fi
G porte poser-membrane id=mille titre=Zzmille x=20000 y=0 largeur=11000 hauteur=3000 >/dev/null
export PILOTE_ETAT ici; seq 0 999 | xargs -P 6 -I{} bash -c 'bash "$ici/piloter.sh" porte poser-texte id=n{} dans=mille x=$((20100 + ({} % 40) * 265)) y=$((100 + ({} / 40) * 110)) largeur=240 "Texte numéro {}, avec **du gras**" > /dev/null 2>&1'
minimiser Zzmille mille; va "mille textes" mille Zzmille
G porte poser-membrane id=dehors titre=Zzdehors x=40000 y=0 largeur=3000 hauteur=2400 >/dev/null
G porte poser-membrane id=dedans titre=Zzdedans dans=dehors x=40200 y=200 largeur=1500 hauteur=1200 >/dev/null
for i in $(seq 0 19); do G porte poser-texte id=d$i dans=dedans x=$((40300 + i % 4 * 300)) y=$((320 + i / 4 * 150)) "Petit $i" >/dev/null; done
minimiser Zzdedans dedans; minimiser Zzdehors dehors; va "une minimisée dans une autre" dehors Zzdehors
G capture "${CAPTURE:-$D/x.png}"
