#!/usr/bin/env bash
# **Une membrane pleine ne s'aimante pas sur ce qu'une autre contient** (SNAP-5, fiche 465), à la vraie souris. M,
# pleine de textes, se prend par son bord et mord sur N, son centre dehors ; un petit texte de N est en y = 300. Pour
# chaque hauteur visée, le script rend la place obtenue : « visé 303 → 300 », l'aimant a pris le texte caché.
#   bash outils/pilote/essai_aimant_465.sh <dossier> <binaire> <y visé>…
set -u
D=$1; exe=$2; shift 2; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
export PILOTE_ETAT=$D/etat
G() { bash "$P" "$@"; }
V() { python3 "$ici/viser.py" "$D/sortie/sortie.txt" "$1" "$2" 1 1 nw; }
place() { G porte lire ids=M 2>&1 | grep -o '"boite":{[^}]*}' | head -1; }
trap 'G arreter >/dev/null 2>&1' EXIT
mkdir -p "$D/maison/state/glucose/brouillons"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
for _ in $(seq 60); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 2
# Un Glucose neuf demande l'accord de l'agent : « Autoriser » est le bouton choisi ; puis sa carte d'accueil s'en va.
G porte lire > /dev/null 2>&1; sleep 0.5; G touche Tab; sleep 0.2; G touche Return; sleep 0.5
accueil=$(G porte lire 2>&1 | grep -o '"id":"[^"]*"' | head -1 | cut -d'"' -f4)
{
  G porte retirer ids="$accueil"
  G porte poser-membrane id=N titre=N x=700 y=0 largeur=600 hauteur=700
  G porte poser-texte id=cache texte=caché x=1000 y=300 dans=N
  G porte poser-membrane id=M titre=M x=0 y=0 largeur=500 hauteur=420
  for i in 0 1 2 3 4 5; do G porte poser-texte id=m$i texte="petit $i" x=$((40 + 220 * (i % 2))) y=$((60 + 110 * (i / 2))) dans=M; done
} > "$D/poser.txt" 2>&1
G aller 700 300; G molette 12 400; sleep 1
# La caméra se lit dans la trace : attendre qu'elle ne bouge plus, sinon la première prise tombe à côté.
a=; for _ in $(seq 30); do G aller 700 $((300 + RANDOM % 9)); sleep 0.4; b=$(V 0 0),$(V 900 0); [ "$a" = "$b" ] && break; a=$b; done
[ -n "${VOIR:-}" ] && G capture "$D/scene.png"
depart=$(place); echo "départ : $depart"
for y in "$@"; do
  G clic $(V -150 600); sleep 0.5  # rien de choisi : ses poignées prendraient l'appui
  a=$(V "${PRISE_X:-120}" "${PRISE_Y:-0}"); b=$(V $((300 + ${PRISE_X:-120})) $((y + ${PRISE_Y:-0})))
  G aller $a; sleep 0.2; G presser; sleep 0.2; G glisser $a $b 300 60; sleep 0.6
  G capture "$D/tenu-$y.png"
  G relacher; sleep 0.5
  echo "visé $y → $(place)"
  G ctrl z; sleep 0.8; [ "$(place)" = "$depart" ] || { echo "le départ n'est pas revenu"; exit 1; }
done
