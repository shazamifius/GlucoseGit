#!/usr/bin/env bash
# **Ce que coûte à l'image de glisser et d'agrandir**, à la vraie souris, sur une copie d'un document : une membrane
# qui tient un long texte va et vient, puis ce texte se tire par son bord droit. Par geste : les images dessinées,
# celles que l'écran a ratées, la médiane, le p99 et la pire, en millisecondes. Une mesure seule ne dit rien : jouer
# deux binaires en alternance, sans rien d'autre qui calcule sur la machine. La copie s'efface en sortant ; aucune
# image du document n'est prise.
#   bash outils/pilote/mesure_glisser.sh <binaire> [document.glucose]
set -u
exe=$1; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh; doc=${2:-$ici/../../GLUCOSE PROJET.glucose}
D=$(mktemp -d /tmp/gp.mesure.XXXX); export PILOTE_ETAT=$D/etat; T=$D/sortie/sortie.txt
G() { bash "$P" "$@"; }
V() { python3 "$ici/viser.py" "$T" "$1" "$2" "$3" "$4" "$5"; }
trap 'G arreter >/dev/null 2>&1; rm -rf "$D"' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"; cp "$doc" "$D/maison/state/glucose/brouillons/mesure.glucose"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
for _ in $(seq 40); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 3
(G porte lire niveau=plan > /dev/null 2>&1 &) ; sleep 1; G touche Tab; sleep 0.2; G touche Return; sleep 0.5
long="Zzmesure. $(for i in $(seq 40); do printf 'Paragraphe %s : une phrase assez longue pour revenir à la ligne plusieurs fois quand son bord se resserre, avec **du gras**, et une suite.\n\n' "$i"; done)"
G porte poser-membrane id=mesure-m titre=M largeur=1000 hauteur=900 > "$D/poser.txt" 2>&1
G porte poser-texte id=mesure-t texte="$long" largeur=800 dans=mesure-m >> "$D/poser.txt" 2>&1
boite() { G porte lire ids="$1" 2>&1 | grep -o '"boite":{[^}]*}' | head -1 | grep -oE -- '-?[0-9.]+' | tr '\n' ' '; }
G ctrl f; sleep 0.8; G taper Zzmesure; sleep 1; G touche Return; sleep 1.5; G touche Escape; sleep 0.5; G touche Escape; sleep 1
calme() { a=; for _ in $(seq 20); do G aller 700 $((300 + RANDOM % 9)); sleep 0.2; b=$(V 0 0 1000 1 nw),$(V 0 0 1000 1 ne); [ "$a" = "$b" ] && break; a=$b; done; }
calme; echo "la caméra : (0,0) et (1000,0) en $b"
# va <nom> <x> <y> : appuie là, va et vient deux secondes, lâche ; puis lit les images de ce temps.
va() {
  G aller "$2" "$3"; sleep 0.4; G presser; sleep 0.2; n=$(wc -l < "$T")
  for pas in "0 -90" "-90 40" "40 -120" "-120 10"; do set -- "$1" "$2" "$3" $pas; G glisser $(($2 + $4)) "$3" $(($2 + $5)) $(($3 + $5 / 9)) 500 125; sleep 0.53; done
  m=$(wc -l < "$T"); G relacher; sleep 0.8
  sed -n "$n,${m}p" "$T" | grep -a 'frame #' | grep -oaE 'total=[0-9.]+|tempo_ratee=[0-9.]+' | awk -F= -v nom="$1" '
    /total/ { t[++n] = $2 + 0 } /ratee/ { r += $2 }
    END { for (i = 2; i <= n; i++) { v = t[i]; for (j = i - 1; j && t[j] > v; j--) t[j + 1] = t[j]; t[j + 1] = v }
          printf "%s : %d images, %d ratées, médiane %.2f, p99 %.2f, pire %.2f ms\n", nom, n, r, t[int((n + 1) / 2)], t[int(n * .99) + (n < 100)], t[n] }'
}
avant=$(boite mesure-m); set -- $avant; va "membrane" $(V "$1" "$2" "$3" "$4" nw | awk '{ print $1 + 60, $2 + 1 }')
[ "$(boite mesure-m)" != "$avant" ] || { echo "la membrane n'a pas bougé : la mesure ne vaut rien"; exit 1; }
set -- $(boite mesure-t); G clic $(V "$1" "$2" "$3" "$4" centre); sleep 0.5
avant=$(boite mesure-t); va "long texte" $(V "$1" "$2" "$3" "$4" ne | awk '{ print $1 }') $(V "$1" "$2" "$3" "$4" centre | awk '{ print $2 }')
[ "$(boite mesure-t | cut -d' ' -f3)" != "$(echo "$avant" | cut -d' ' -f3)" ] || { echo "le texte n'a pas changé de largeur : la mesure ne vaut rien"; exit 1; }
