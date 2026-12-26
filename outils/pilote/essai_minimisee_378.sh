#!/usr/bin/env bash
# **L'essai du 🐞 378** : entré dans une membrane minimisée, on la supprime ; ses nœuds restent au même point de l'écran, `Ctrl+Z`
# et `Ctrl+Y` compris. Au premier niveau, puis dans une minimisée qui en contient une autre. Les quatre captures se comparent là
# où sont les deux nœuds : seul le cadre de la membrane change. Une minute environ.
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_minimisee_378.sh <dossier neuf>
set -u
D=$1; P=$(cd "$(dirname "$0")" && pwd)/piloter.sh; [ -e "$D" ] && { echo "$D existe déjà" >&2; exit 2; }
un() { # un <portée ou non>
  local d=$D/$1; mkdir -p "$d"
  G() { PILOTE_ETAT=/tmp/glucose-pilote-378-$1 bash "$P" "${@:2}"; }
  g() { G "$1" "${@:2}"; }
  palette() { g "$1" ctrlmaj p; sleep 1; g "$1" taper "$2"; sleep 0.8; g "$1" touche Return; sleep 1.5; }
  # L'accord des agents se retient avec un document : une première ouverture l'écrit.
  g "$1" demarrer "$d/maison" "$d/s0"; sleep 5; g "$1" touche t; sleep 0.4; g "$1" clic 900 900; sleep 0.8; g "$1" taper x; g "$1" touche Escape; sleep 2; g "$1" arreter
  g "$1" demarrer "$d/maison" "$d/s1" GLUCOSE_PERF=1; sleep 5; g "$1" touche Escape
  local dans=(); [ "$1" = portee ] && dans=(dans=dehors)
  [ "$1" = portee ] && g "$1" porte poser-membrane id=dehors titre=Dehors x=4000 y=0 largeur=2600 hauteur=2000
  g "$1" porte poser-membrane id=m titre=Cachette x=4200 y=300 largeur=1500 hauteur=1200 "${dans[@]}"
  g "$1" porte poser-texte id=a dans=m x=4400 y=600 "Premier nœud, il ne saute pas"
  g "$1" porte poser-texte id=b dans=m x=5000 y=1000 "Second nœud, lui non plus"
  g "$1" porte poser-texte id=voisine x=7000 y=300 "Voisine"
  # On la choisit par la recherche, on y entre, sa languette la minimise ; puis sa boîte se rétrécit, et son contenu avec.
  entrer() { g "$1" ctrl f; sleep 0.8; g "$1" taper "$2"; sleep 1; g "$1" touche Return; sleep 1.5; palette "$1" "Entrer dans la membrane"; }
  minimiser() { entrer "$1" "$2"; g "$1" languette minimiser; sleep 0.4; g "$1" presser; g "$1" relacher; sleep 1; g "$1" porte poser-membrane id="$3" largeur=500 hauteur=400; }
  [ "$1" = portee ] && minimiser "$1" Dehors dehors && g "$1" touche Escape && sleep 1
  minimiser "$1" Cachette m; g "$1" touche Escape; sleep 1; g "$1" capture "$d/0-dehors.png"
  entrer "$1" Cachette; g "$1" aller 20 1000; sleep 1
  g "$1" capture "$d/1-dedans.png"; g "$1" touche Delete; sleep 1.5; g "$1" capture "$d/2-supprimee.png"
  g "$1" ctrl z; sleep 1.5; g "$1" capture "$d/3-rendue.png"; g "$1" ctrl y; sleep 1.5; g "$1" capture "$d/4-refaite.png"
  g "$1" porte lire > "$d/lire.json"; g "$1" arreter
}
un seule > "$D.seule.txt" 2>&1 & un portee > "$D.portee.txt" 2>&1 & wait
