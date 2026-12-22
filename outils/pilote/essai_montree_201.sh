#!/usr/bin/env bash
# **On touche la boîte qu'on voit, et le texte qui défile se repeint** (🐞 201 et 214, fiche 450) : le vrai
# Glucose hors écran, vingt lignes arrêtées par une photo verrouillée (`mur`, à 300). D'abord la molette :
# le texte défile. Puis **le mur est retiré** : le texte montre ses vingt lignes, sa boîte enregistrée s'arrête
# toujours au mur. Ouvrir le document ne suffit pas à faire le cas : l'ouverture y remet la hauteur montrée
# (fiche 441). Un cadre, un clic et une flèche dans la partie qui dépasse ; rend ce qui est choisi à chaque pas.
#   ABIMER=<abimer_un_document> DOC=<un document à copier> bash outils/pilote/essai_montree_201.sh <dossier> <binaire>
set -u
D=$1; exe=$2; ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh
export PILOTE_ETAT=$D/etat
G() { bash "$P" "$@"; }
choisi() { G porte lire tableau=board-1 2>&1 | grep -o '"selection":\[[^]]*\]' | head -1; }
V() { python3 "$ici/viser.py" "$D/sortie/sortie.txt" "$1" "$2" 1 1 nw; }
# Le document s'ouvre dans le rideau d'une membrane, où le texte n'est pas : Échap en sort, et la vue vole au
# tableau. Viser avant trace le cadre à côté, sur les deux binaires, et l'essai ne dit rien. Partie (elle n'est plus où elle était, `depart`), puis posée.
Z() { V "$1" "$2" | tr " " ,; }  # le coin d'une capture recadrée
# Échap garde la sélection : un clic hors de la membrane la vide.
vider() { G clic $(V -470 60); sleep 0.8; echo "vidé : $(choisi)"; }
sortir() {
  local a b depart; depart=$(V 0 0); a=$depart; G touche Escape
  for _ in $(seq 40); do sleep 0.5; b=$(V 0 0); [ "$b" != "$depart" ] && [ "$a" = "$b" ] && return; a=$b; done
  echo "la vue n'a pas bougé, ou bouge encore : l'essai ne vaut rien"; exit 1
}
trap 'G arreter >/dev/null 2>&1' EXIT
mkdir -p "$D/docs" "$D/maison/state/glucose/brouillons"
"$ABIMER" "$DOC" "$D/docs/a.glucose" mur >/dev/null && "$ABIMER" "$D/docs/a.glucose" "$D/docs/carnet.glucose" basse >/dev/null || exit 1
printf '%s' "$D/docs/carnet.glucose" > "$D/maison/state/glucose/brouillons/dernier-document.txt"
G demarrer "$D/maison" "$D/sortie" GLUCOSE_EXE="$exe" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null 2>&1
for _ in $(seq 60); do [ -n "$(ls "$D/maison/state/glucose/attention" 2>/dev/null)" ] && break; sleep 0.5; done; sleep 3
sortir
c=$(V -20 218); G clic $c; sleep 0.8; echo "choisi : $(choisi)"
G aller $c; sleep 0.3; G molette 3; sleep 1; G capture "$D/1-defile.png" "$(Z -130 140) 330x200"
vider
G porte retirer ids=mur tableau=board-1 > "$D/retirer.txt" 2>&1; sleep 1
G porte poser-texte id=but texte=but x=250 y=370 tableau=board-1 > "$D/poser.txt" 2>&1
G porte relier id=trait source=but cible=basse tableau=board-1 > "$D/relier.txt" 2>&1; sleep 1.5
G capture "$D/2-fleche.png" "$(Z -130 260) 700x240"
# Le cadre : entre 310 et 390, sous la boîte enregistrée (150 à 270), à cheval sur le bord gauche du texte.
a=$(V -130 310); b=$(V -50 390)
G aller $a; G maj-tenir 5000; sleep 1.7; G presser; sleep 0.2; G glisser $a $b 400 60; sleep 0.8; G relacher; sleep 1.5
echo "cadre $a -> $b : $(choisi)"
sleep 2.5; vider  # Maj est encore tenu, et garderait la sélection
c=$(V -20 380); G clic $c; sleep 0.8; echo "clic $c : $(choisi)"
