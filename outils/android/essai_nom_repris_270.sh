#!/usr/bin/env bash
# **Un nom repris n'emmène personne chez les autres** (🐞 270, fiche 530) : le téléphone partage un canevas, un Glucose de bureau
# (A) y entre. Le téléphone range ce canevas (« commun », son premier mot), le fichier est effacé, un document privé se range sous le même nom :
# relancé, il reste privé. Puis le vrai fichier est remplacé par le privé : pareil, et Glucose le dit. A ne doit jamais lire « secret ».
# Lance et coupe lui-même une salle locale (port 8799, ou SALLE_PORT). Efface les données de Glucose sur ce téléphone.
# Une application publiée ne prend pas de réglage au lancement : `EN_LIGNE=1` l'essaie par le vrai relais, dans une salle neuve.
#
#   GLUCOSE_EXE=<binaire du bureau> GLUCOSE_TELEPHONE=… [GLUCOSE_ANDROID=…] bash outils/android/essai_nom_repris_270.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,9p' "$0"; exit 2; }
D=$1; mkdir -p "$D/salle"; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${SALLE_PORT:-8799}; A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
F=/data/data/$A/files/glucose
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 30); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
dit() { T adb logcat -d -s Glucose 2>/dev/null | grep -q "$1"; }
nomme() { sh_ cat $F/identite.txt | grep -q choisie; }
lance() { T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null; attendre dit 'fenetre :' > /dev/null; sleep 2; }
tuer() { sh_ am force-stop $A; }
menu() { sh_ "input tap 540 1900; input tap 540 1900"; sleep 1.5; }
collaborer() { menu; sh_ input tap 300 1377; sleep 1.2; sh_ input text collaborer; sleep 1.2; sh_ input keyevent 66; sleep 1.8; }
entree() { sh_ input tap 985 2220; }

A() { PILOTE_ETAT="$D/etat-a" bash "$ICI/../pilote/piloter.sh" "$@"; }
R=$F/canevas-partages.json; DOC="$F/documents/commun.glucose"
# Ce que A a reçu est dans son fichier, en différences : un mot qui ne finit pas comme « Nouveau texte ».
a_lit() { grep -aqs "$1" "$D"/a/state/glucose/brouillons/*.glucose; }
la() { sh_ "ls '$1' 2>/dev/null" | grep -q .; }
# Les raccourcis du bureau marchent au téléphone, et ne dépendent pas de la place du menu : Ctrl+N, et T puis un toucher. Retour, puis un
# toucher dans le vide, referme la saisie.
nouveau() { sh_ input keycombination 113 42; sleep 1.5; T capture "$D/nouveau-$1.png"; sh_ input keyevent 66; sleep 2; }
ecrire() { sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 1300; sleep 2; sh_ input text "$1"; sleep 1.5; T capture "$D/ecrit-$1.png"; sh_ input keyevent 4; sleep 1; sh_ input tap 1000 700; sleep 1; }

if [ -z "${EN_LIGNE:-}" ]; then
# Dans sa propre session : la couper ne touche qu'elle.
setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
  _ "$D/relais.pid" "$ICI/../porte" "$PORT" "$D/salle" > "$D/relais.txt" 2>&1 &
fi
# Le réglage du lancement s'efface aussi : resté sur le téléphone, il fait planter en boucle l'application publiée, et cache
# à Android comment Glucose a fini.
export GLUCOSE_EXE; trap 'A arreter; [ -n "${EN_LIGNE:-}" ] || pkill -s "$(cat "$D/relais.pid")"; sh_ "setprop wrap.$A \"\""' EXIT
[ -n "${EN_LIGNE:-}" ] || for _ in $(seq 60); do curl -s -m1 -o /dev/null http://127.0.0.1:$PORT && break; sleep 0.5; done
[ -n "${EN_LIGNE:-}" ] || curl -s -m1 -o /dev/null http://127.0.0.1:$PORT || { echo "la salle locale ne répond pas : $D/relais.txt"; exit 2; }
T adb root > /dev/null; sleep 3; T adb wait-for-device
tuer; sh_ pm clear $A > /dev/null
# Une salle sans https ne se rejoint que sur son propre appareil : son port se prête au téléphone.
[ -n "${EN_LIGNE:-}" ] || { T adb reverse tcp:$PORT tcp:$PORT > /dev/null; sh_ "setprop wrap.$A 'GLUCOSE_RELAIS=http://127.0.0.1:$PORT'"; }
lance; sh_ input tap 540 1665; sleep 1


collaborer; sh_ input tap 540 1232; sleep 2.5; entree; sleep 4; sh_ input keyevent 4; sleep 1
CODE=$(sh_ cat $R | grep -o 'glucose-[a-z]*-[A-Za-z0-9_-]*' | head -1); [ -n "$CODE" ] || { echo "pas de code"; exit 2; }
A demarrer "$D/a" "$D/a1" GLUCOSE_RELAIS="$([ -n "${EN_LIGNE:-}" ] || echo "http://127.0.0.1:$PORT")" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null; sleep 5
A presse-ecrire "$CODE"; A ctrlmaj p; sleep 0.8; A taper collaborer; sleep 0.8; A touche Return; sleep 1.5; A touche Tab; sleep 0.3; A touche Return
sleep 1.5; A touche Return; sleep 1.5; A touche Return; sleep 4; A touche Escape; sleep 1; A capture "$D/a.png" moitie
ecrire commun; juge "$(attendre a_lit commun)" "A est dans la salle : il lit ce que le téléphone y écrit"
nouveau 1; juge "$(attendre la "$DOC")" "le canevas partagé est rangé : commun"
sh_ "cp '$DOC' $F/vrai; cp $R $F/souvenirs; rm '$DOC'"
ecrire commun; ecrire secret; nouveau 2; juge "$(attendre la "$DOC")" "le document privé reprend son nom"
tuer; lance; sleep 6; T capture "$D/1-repris.png"
dit 'revient dans sa salle' && juge non "un nom repris reste privé" || juge oui "un nom repris reste privé"
a_lit secret && juge non "A n'a rien reçu" || juge oui "A n'a rien reçu"
tuer; sh_ "cp $F/souvenirs $R"; lance; sleep 6; T capture "$D/2-remplace.png"
dit 'revient dans sa salle' && juge non "un fichier remplacé reste privé" || juge oui "un fichier remplacé reste privé"
a_lit secret && juge non "A n'a toujours rien reçu" || juge oui "A n'a toujours rien reçu"
tuer; sh_ "cp $F/vrai '$DOC'"; lance
juge "$(attendre dit 'revient dans sa salle')" "le vrai, remis à sa place, retrouve sa salle"; sleep 3; T capture "$D/3-le-vrai.png"
echo "À regarder : 2-remplace.png dit que ce document n'est pas entré ; 3-le-vrai.png montre « commun »"
exit $faux
