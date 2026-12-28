#!/usr/bin/env bash
# **L'aimant propose, la main dispose**, à la vraie souris. Une membrane « T » se glisse sous une membrane
# « H » : son bord gauche passe à quelques pixels de celui de H, et des mains différentes la lâchent là.
#   sur       d'un trait, en dépassant de six pixels puis en revenant à trois : le lâcher l'aligne
#   tremble   arrêtée à trois pixels, elle frémit d'un pixel une demi-seconde : le lâcher l'aligne encore
#   cote      arrêtée à trois pixels, elle a vu le fantôme et va à six : elle pose là où elle est
#   revient   comme « cote », puis elle s'en va et revient d'un trait : le fantôme est revenu, il vaut
#   taille    le bord droit de T tiré à trois pixels de celui de H : le lâcher prend la largeur de H
# Chaque ligne dit où T est tenue, en pixels de l'écran depuis la ligne, puis où elle est posée.
#   bash outils/pilote/essai_fantome.sh <dossier> <binaire> [main…]
set -u
D=$1; exe=$2; shift 2; mains=${*:-sur tremble cote revient taille}
ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
export PILOTE_ETAT=$D/etat
G() { bash "$P" "$@"; }
V() { python3 "$ici/viser.py" "$D/sortie/sortie.txt" "$1" "$2" 1 1 nw; }
boite() { G porte lire ids=T 2>&1 | grep -o '"boite":{[^}]*}' | head -1; }
trap 'G arreter >/dev/null 2>&1' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
for _ in $(seq 60); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 2
G porte lire > /dev/null 2>&1; sleep 0.5; G touche Tab; sleep 0.2; G touche Return; sleep 0.5
accueil=$(G porte lire 2>&1 | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
{
  G porte retirer ids="$accueil"
  G porte poser-membrane id=H titre=H x=0 y=0 largeur=400 hauteur=150
  G porte poser-membrane id=T titre=T x=60 y=300 largeur=300 hauteur=200
  G porte poser-texte id=dedans texte="dans T" x=100 y=360 dans=T
} > "$D/poser.txt" 2>&1
# Dézoomer jusqu'à ce que tout tienne à l'écran ; la vue doit être arrêtée avant de viser.
calme() { a=; for _ in $(seq 30); do G aller 700 $((300 + RANDOM % 9)); sleep 0.2; b=$(V 0 0),$(V 1000 0); [ "$a" = "$b" ] && break; a=$b; done; }
large() { set -- $(V 0 0) $(V 1000 0); echo $((${3%.*} - ${1%.*})); }
calme; for _ in $(seq 12); do [ "$(large)" -le 1300 ] && break; G molette 2 100; sleep 0.6; calme; done
echo "zoom : 1000 unités du monde font $(large) pixels ; (0,0) est en $(V 0 0)"
[ "$(large)" -le 1300 ] || { echo "trop zoomé : l'essai ne vaut rien"; exit 1; }
depart=$(boite); echo "départ : $depart"
# La main, en pixels de l'écran : l'appui, puis un déplacement depuis lui.
va() { G glisser $((X + $1)) $((Y + $3)) $((X + $2)) $((Y + $4)) "$5" 125; sleep "$(python3 -c "print($5 / 1000 + 0.03)")"; }
for main in $mains; do
  G clic $(V -120 560); sleep 0.6
  if [ "$main" = taille ]; then
    G clic $(V 60 480); sleep 0.6; set -- $(V 360 400); ligne=$(set -- $(V 400 400); echo "$1")
  else
    set -- $(V 60 480); ligne=$(set -- $(V 0 480); echo "$1")
  fi
  X=${1%.*}; Y=${2%.*}; L=$((${ligne%.*} - X))
  G aller $X $Y; sleep 0.3; G presser; sleep 0.2
  case $main in
    sur) va 0 $((L - 6)) 0 20 300; va $((L - 6)) $((L + 3)) 20 20 60 ;;
    tremble) va 0 $((L + 3)) 0 20 300; for _ in $(seq 10); do va $((L + 3)) $((L + 4)) 20 20 25; va $((L + 4)) $((L + 3)) 20 20 25; done ;;
    cote) va 0 $((L + 3)) 0 20 300; sleep 0.6; G capture "$D/vu.png"; va $((L + 3)) $((L + 6)) 20 20 60 ;;
    revient) va 0 $((L + 3)) 0 20 300; sleep 0.6; va $((L + 3)) $((L + 6)) 20 20 60; va $((L + 6)) $((L + 80)) 20 20 200; va $((L + 80)) $((L + 3)) 20 20 200 ;;
    taille) va 0 $((L - 3)) 0 0 300; G capture "$D/taille.png" ;;
  esac
  G capture "$D/tenu-$main.png"; tenu=$(boite)
  G relacher; sleep 0.6
  echo "$main : tenu $tenu → posé $(boite)"
  G ctrl z; sleep 0.8; [ "$(boite)" = "$depart" ] || { echo "un seul Ctrl+Z n'a pas rendu le départ : $(boite)"; exit 1; }
done
