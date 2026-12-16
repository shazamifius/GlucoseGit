#!/usr/bin/env bash
# **L'essai du 🐞 139** (fiche 389) : le vrai Glucose hors écran, une flèche « contredit » dans une
# minimisée, entre deux nœuds lointains (4 000 et 6 000) : sa place vraie sort des cellules de
# l'index (2 000) où elle se dessine, réduite. La languette « Minimiser » se vise par la place que
# l'application calcule pour son clic (`piloter.sh languette`), jamais par une coordonnée à la main.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_pastille_139.sh <dossier>   (la scène : 4-minimisee.png)
#   bash outils/pilote/essai_pastille_139.sh <dossier> survoler <x> <y>       (la pastille vue sur la capture)
#
# Le verdict, à l'œil sur 5-survolee.png et 6-a-cote.png (200 × 100 autour d'elle) : la souris sur
# elle, la pastille s'efface ; à côté, elle revient. L'ancien code ne la trouvait pas.
set -u
D=$1
P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
V=$(cd "$(dirname "$0")" && pwd)/viser.py
G() { PILOTE_ETAT=/tmp/glucose-pilote-139 bash "$P" "$@"; }
palette() { G ctrlmaj p; sleep 1; G taper "$1"; sleep 0.8; G touche Return; }
boite() { G porte lire ids=m | python3 -c 'import json,sys; t=sys.stdin.read(); b=json.loads(t[t.index("{"):])["noeuds"][0]["boite"]; print(b["x"], b["y"], b["largeur"], b["hauteur"])'; }
coin() { python3 "$V" "$D/sortie/sortie.txt" $(boite) "$1"; }

if [ "${2:-}" = survoler ]; then
  zone="$(($3 - 100)),$(($4 - 50)) 200x100"
  G aller "$3" "$4"; sleep 1.5; G capture "$D/5-survolee.png" "$zone"
  G aller "$3" $(($4 + 130)); sleep 1.5; G capture "$D/6-a-cote.png" "$zone"
  exit 0
fi
G arreter >/dev/null 2>&1; rm -rf "$D"; mkdir -p "$D"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_PERF=1
sleep 18
(G porte poser-membrane id=m titre="Réduite" x=0 y=0 largeur=900 hauteur=420 >/dev/null 2>&1 &)
sleep 3; G clic 960 604; sleep 3
G porte poser-membrane id=m titre="Réduite" x=0 y=0 largeur=900 hauteur=420 >/dev/null
G porte poser-texte id=t texte="Avant" x=40 y=80 largeur=160 dans=m >/dev/null
palette "Tout cadrer"; sleep 3
# Choisie d'un clic dans son vide, en focus, minimisée par sa languette.
read -r X Y < <(coin sw); G clic $((X + 30)) $((Y - 30)); sleep 1
palette "Entrer dans la membrane"; sleep 3
read -r X Y < <(python3 "$V" "$D/sortie/sortie.txt" languette minimiser) || { G arreter; exit 1; }
G clic "$X" "$Y"; sleep 2; G touche Escape; sleep 1
G capture "$D/1-minimisee.png"
# Deux nœuds lointains et leur flèche : la porte agrandit la membrane à son contenu.
G porte poser-texte id=a texte="Près" x=4000 y=300 largeur=160 dans=m >/dev/null
G porte poser-texte id=w texte="Loin" x=6000 y=80 largeur=160 dans=m >/dev/null
G porte relier id=g source=a cible=w relation=contredit >/dev/null
palette "Tout cadrer"; sleep 3
# Sa poignée tirée de 1 200 pixels vers la gauche : la minimisée rétrécit, son contenu se réduit.
read -r X Y < <(coin sw); G clic $((X + 30)) $((Y - 30)); sleep 1
read -r X Y < <(coin se); G aller "$X" "$Y"; sleep 0.6; G presser; sleep 0.4
for dx in 100 400 800 1200; do G aller $((X - dx)) "$Y"; sleep 0.25; done
G relacher; sleep 1.5; G touche Escape; sleep 0.5
palette "Tout cadrer"; sleep 3; G aller 1900 150; sleep 0.5
G capture "$D/4-minimisee.png"
echo "la boîte de m : $(boite) ; la pastille se cherche sur $D/4-minimisee.png"
