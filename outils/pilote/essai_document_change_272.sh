#!/usr/bin/env bash
# **Le document change pendant que la salle se fait attendre** (🐞 272 et 273, fiche 530) : deux vrais Glucose. B a rejoint A
# et nommé le canevas. Le relais coupé, B est relancé : il attend de revenir.
#   `quitter` : il quitte le partage, écrit « seulmoi », se relance ; le relais rendu, rien n'arrive chez A.
#   `changer` : il ouvre un document neuf, y écrit « secret » ; le relais rendu, A n'a pas « secret », et n'a rien perdu.
# Avant le remède, le retour se fondait avec le document du moment.
#   `rouvrir` (🐞 365) : le relais tourne. Il ouvre un document neuf, puis rouvre le sien sans relancer Glucose, et y écrit
#   « revenu » : A le reçoit. Avant le remède, B restait hors de la salle, sans un mot.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_document_change_272.sh <dossier> quitter|changer|rouvrir
#
# Lance et coupe un relais local (ports 8794, 8796 et 8798 : les scènes se jouent ensemble ;
# la même, sur deux binaires à la fois : `PORT=` un autre). Regarder `attend.png` et `a.png`.
set -u
D=$1; ICI=$(cd "$(dirname "$0")" && pwd); PORT=${PORT:-$(case $2 in quitter) echo 8796 ;; rouvrir) echo 8798 ;; *) echo 8794 ;; esac)}; RELAIS=http://127.0.0.1:$PORT
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
MODE=$2
A() { PILOTE_ETAT=/tmp/glucose-pilote-doc-$MODE-$PORT-a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-doc-$MODE-$PORT-b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
lit() { "$1" porte lire cherche="$2" 2>/dev/null | grep -q "\"passage\"[^}]*$2"; }
b_ecrit() { grep -aqs "$1" "$D"/b/state/glucose/brouillons/*.glucose; }
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 0.8; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
vit() { local c; c=$(cat "/tmp/glucose-pilote-doc-$MODE-$PORT-${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 0.8; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
demarrer() { "$1" demarrer "$D/${1,,}" "$D/$2" GLUCOSE_RELAIS="$RELAIS" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; }
# Le SIGTERM de la relance, au seul Glucose de B ; puis son compositeur.
arreter_b() { local p; for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$D/b" && kill -TERM "$p"; done; sleep 2; B arreter; }
# Le relais dans sa propre session : le couper ne touche que lui.
relais() { setsid bash -c 'echo $$ > "$1"; cd "$2" && exec npx wrangler dev --ip 127.0.0.1 --port "$3" --inspector-port "$(($3 + 1000))" --persist-to "$4"' \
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
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
# Son nom, le code, puis « Ne pas enregistrer » son document à lui.
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 5
B touche Escape; sleep 1; texte B 300 850 derriere
juge "$(attendre lit A derriere)" "B a rejoint : A lit ce qu'il écrit"
[ $faux = 0 ] || { echo "Pas jouée : B n'a pas rejoint (une machine chargée ?)"; exit 2; }

# Sans sélecteur de fichier, Glucose demande le chemin au clavier : il remplace celui qui est proposé.
nommer() { B presse-ecrire "$1"; [ "$2" = sous ] && B ctrlmaj s || B ctrl s; sleep 2.5; B ctrl a; B ctrl v; sleep 0.5; B capture "$D/nommer-$2.png"; B touche Return; sleep 1.5; }
b_garde() { grep -aqs "$2" "$1"; }

nommer() { B presse-ecrire "$1"; B ctrl s; sleep 2.5; B ctrl a; B ctrl v; sleep 0.5; B touche Return; sleep 1.5; }
b_garde() { grep -aqs "$1" "$D"/b/*.glucose "$D"/b/state/glucose/brouillons/*.glucose; }
nommer "$D/b/premier.glucose"; sleep 2
[ "$2" = rouvrir ] || { arreter_b; couper; demarrer B b2; attendre vit B >/dev/null; sleep 3; }
case $2 in
rouvrir)
  B ctrl n; sleep 1.5; B touche Return; sleep 2; B capture "$D/neuf.png" # « Créer »
  B ctrl o; sleep 1.5; B taper premier; sleep 0.8; B capture "$D/ouvrir.png"; B touche Return
  sleep 6; B capture "$D/attend.png"
  dans_le_sien() { grep -aqs revenu "$D/b/premier.glucose"; }
  texte B 900 750 revenu; juge "$(attendre dans_le_sien)" "B l'a écrit dans son document rouvert"
  juge "$(attendre lit A revenu)" "A reçoit ce que B écrit après avoir rouvert"
  A capture "$D/a.png"
  for t in devant derriere; do juge "$(attendre lit A $t)" "A a toujours « $t »"; done
  grep -h "canevas partagé" "$D"/b1/sortie.txt | tail -5
  exit $faux ;;
quitter)
  collaborer B 3; sleep 1.5; B capture "$D/attend.png"; B touche Escape; sleep 0.5 # « Quitter le partage », le quatrième
  mot=seulmoi; texte B 900 750 $mot; juge "$(attendre b_garde $mot)" "B l'a écrit"
  arreter_b; relais; demarrer B b3; attendre vit B >/dev/null; sleep 8 ;;
changer)
  B ctrl n; sleep 2; B touche Return; sleep 2; B capture "$D/attend.png"
  mot=secret; texte B 900 750 $mot; juge "$(attendre b_garde $mot)" "B l'a écrit dans un document neuf"
  relais; sleep "${RETOUR:-35}"; B capture "$D/apres.png" ;;
esac
A capture "$D/a.png"
lit A $mot && juge non "A n'a pas reçu « $mot »" || juge oui "A n'a pas reçu « $mot »"
for t in devant derriere; do juge "$(attendre lit A $t)" "A a toujours « $t »"; done
grep -h "canevas partagé" "$D"/b2/sortie.txt "$D"/b3/sortie.txt 2>/dev/null | tail -5
exit $faux
