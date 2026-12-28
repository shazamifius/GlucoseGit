#!/usr/bin/env bash
# **Ce qu'on voit quand une IA écrit pendant qu'on bouge la vue** : le canevas glisse quatre secondes sous le bouton du
# milieu, d'abord seul, puis pendant que vingt textes se posent par la porte, l'un après l'autre ; trois tours en alternance.
# Par tour : les images dessinées, celles que l'écran a ratées, la médiane, le p99 et la pire, en millisecondes.
#   bash outils/pilote/mesure_ia_ecrit.sh <binaire> <document.glucose>     (une copie en est faite, et s'efface)
set -u
exe=$1; doc=$2; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
D=$(mktemp -d /tmp/gp.mesure.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
G() { bash "$P" "$@"; }
trap 'G arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"; cp "$doc" "$D/maison/state/glucose/brouillons/mesure.glucose"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
for _ in $(seq 40); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 3
(G porte lire niveau=plan > /dev/null 2>&1 &) ; sleep 1; G touche Tab; sleep 0.2; G touche Return; sleep 0.5   # l'accord de cette IA
G porte poser-membrane id=mesure-m titre=M largeur=3000 hauteur=3000 > "$D/poser.txt" 2>&1
grep -q '"id"' "$D/poser.txt" || { echo "la porte n'a rien posé : $(tail -c 300 "$D/poser.txt")"; exit 1; }
tour() { # tour <nom> <combien de textes>
  G aller 1300 600; sleep 0.4; G milieu-presser; sleep 0.2; n=$(wc -l < "$T"); poses=0
  (for pas in "1300 700" "700 1300" "1300 700" "700 1300"; do set -- $pas; G glisser "$1" 600 "$2" 500 950 125; sleep 1; done) & main=$!
  debut=$(date +%s%N)
  for i in $(seq "$2"); do G porte poser-texte id="mesure-$1-$i" texte="Un texte posé par une IA, le numéro $i." dans=mesure-m 2>&1 | grep -q '"id"' && poses=$((poses + 1)); done
  duree=$((($(date +%s%N) - debut) / 1000000)); wait $main; m=$(wc -l < "$T"); G milieu-relacher; sleep 0.8
  sed -n "$n,${m}p" "$T" | grep -a 'frame #' | grep -oaE 'total=[0-9.]+|tempo_ratee=[0-9.]+' | awk -F= -v nom="$1, $poses textes posés en $duree ms" '
    /total/ { t[++n] = $2 + 0 } /ratee/ { r += $2 }
    END { for (i = 2; i <= n; i++) { v = t[i]; for (j = i - 1; j && t[j] > v; j--) t[j + 1] = t[j]; t[j + 1] = v }
          printf "%s : %d images, %d ratées, médiane %.2f, p99 %.2f, pire %.2f ms\n", nom, n, r, t[int((n + 1) / 2)], t[int(n * .99) + (n < 100)], t[n] }'
}
for t in 1 2 3; do tour "seul-$t" 0; tour "ia-$t" 20; done
grep -a 'carte graphique' "$T" | head -1 | cut -c1-140
