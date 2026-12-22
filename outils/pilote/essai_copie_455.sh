#!/usr/bin/env bash
# **La question de la copie de secours, sans personne devant l'écran** (fiche 455) : deux vrais Glucose, A (un poste
# laissé seul, qui sert de relais) et B (un autre appareil), dans un canevas partagé. A se relance avec une copie d'avant
# dans `recuperation/` : sa question s'ouvre, et **personne n'y répond jamais**. Tout doit marcher derrière elle.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_copie_455.sh <dossier> <racine d'un relais local>
#
# Le relais : `npx wrangler dev --ip 127.0.0.1 --port 8787` dans `outils/porte`. Regarder `a-question.png`.
set -u
D=$1; RELAIS=$2
ICI=$(cd "$(dirname "$0")" && pwd)
export GLUCOSE_EXE
rm -rf "$D"; mkdir -p "$D"
A() { PILOTE_ETAT=/tmp/glucose-pilote-455a bash "$ICI/piloter.sh" "$@"; }
B() { PILOTE_ETAT=/tmp/glucose-pilote-455b bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
# Jusqu'à 30 s : la commande finit-elle par réussir ?
attendre() { for _ in $(seq 60); do "$@" && { echo oui; return; }; sleep 0.5; done; echo non; }
a_lit() { A porte lire cherche="$1" 2>/dev/null | grep -q "\"passage\"[^}]*$1"; }
# Chez B, un agent n'entre qu'avec l'accord de l'administrateur : on lit son document là où il l'écrit.
b_lit() { grep -aqs "$1" "$D"/b/state/glucose/brouillons/*.glucose; }
# Un texte tapé à la main, à cet endroit de l'écran.
texte() { "$1" touche t; sleep 0.4; "$1" clic "$2" "$3"; sleep 1; "$1" taper "$4"; "$1" touche Escape; sleep 0.4; "$1" touche Escape; }
# Sa prise d'abord : un appel sans personne derrière lancerait un second Glucose (🐞 112).
vit() { local c; c=$(cat "/tmp/glucose-pilote-455${1,,}/compo") && [ -S "$c/glucose-agents.sock" ] && "$1" porte lire >/dev/null 2>&1; }
collaborer() { "$1" ctrlmaj p; sleep 1; "$1" taper collaborer; sleep 0.8; "$1" touche Return; sleep 1.5
  for _ in $(seq 1 "$2"); do "$1" touche Tab; sleep 0.3; done; "$1" touche Return; }
pid_de() { for p in $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qx "HOME=$1" && echo "$p"; done | head -1; }
demarrer_a() { A demarrer "$D/a" "$D/$1" GLUCOSE_RELAIS="$RELAIS" >/dev/null; }
trap 'A arreter; B arreter' EXIT

demarrer_b() { B demarrer "$D/b" "$D/$1" GLUCOSE_RELAIS="$RELAIS" >/dev/null; }
# L'accord des agents se retient par document (`piloter.sh consentir`) : chacun en a d'abord un, né d'un texte.
naitre() { sleep 8; texte "$1" 1790 250 ne; sleep 2; "$1" arreter; }
demarrer_a a0 & demarrer_b b0 & wait %1 %2
naitre A & naitre B & wait %1 %2
demarrer_a a1 & demarrer_b b1 & wait %1 %2
attendre vit A > /dev/null; attendre vit B > /dev/null; sleep 3

# 1. A partage, B rejoint.
A porte poser-texte "avant455" > /dev/null
collaborer A 0; sleep 1.5; A touche Return; sleep 3
A presse-lire > "$D/code.txt"; A touche Escape
B presse-ecrire "$(cat "$D/code.txt")"
# Son nom d'abord (« Garder »), puis le code. Son document à lui n'a pas de nom : « Ne pas enregistrer ».
collaborer B 1; sleep 1.5; B touche Return; sleep 1.5; B touche Return; sleep 1.5; B touche Tab; sleep 0.3; B touche Return; sleep 5
B touche Escape; sleep 1
texte B 300 950 "depuisb"; B capture "$D/b-rejoint.png"
juge "$(attendre b_lit avant455)" "B a rejoint : il lit ce que A avait écrit"

# 2. A s'arrête comme systemd l'arrête ; une copie d'avant est là quand il revient.
arreter_a() { # le SIGTERM de la relance, au seul Glucose
  local p; p=$(pid_de "$D/a"); kill -TERM "$p"
  for _ in $(seq 100); do kill -0 "$p" 2>/dev/null || return 0; sleep 0.1; done; return 1; }
arreter_a; A arreter
etat=$D/a/state/glucose/brouillons
doc=$(cat "$etat/dernier-document.txt" 2>/dev/null); [ -f "$doc" ] || doc=$(ls -t "$etat"/*.glucose | head -1)
mkdir -p "$etat/recuperation"
copie="$etat/recuperation/essai-avant-allegement-1797352758273.glucose"
cp "$doc" "$copie"; empreinte=$(sha256sum < "$copie")
demarrer_a a2; attendre vit A >/dev/null; sleep 4
A capture "$D/a-question.png"

# 3. Derrière la question, sans jamais répondre.
juge "$(attendre a_lit avant455)" "un agent autorisé lit"
A porte poser-texte "agent455" > /dev/null
juge "$(attendre a_lit agent455)" "un agent autorisé écrit"
juge "$(attendre b_lit agent455)" "le partage est revenu : B reçoit ce que A écrit"
texte B 900 950 "retour455"
juge "$(attendre a_lit retour455)" "A reçoit ce que B écrit"
A capture "$D/a-apres.png"

# 4. L'arrêt de la relance, la question toujours ouverte.
A porte poser-texte "dernier455" > /dev/null
arreter_a && juge oui "SIGTERM ferme A" || juge non "SIGTERM ferme A"
sleep 0.5; tail -1 "$D/a2/sortie.txt"; A arreter
[ "$(sha256sum < "$copie")" = "$empreinte" ] && juge oui "la copie est là, intacte" || juge non "la copie est là, intacte"
[ -e "$copie.garder" ] && juge non "personne n'a répondu à sa place" || juge oui "personne n'a répondu à sa place"
demarrer_a a3; attendre vit A >/dev/null; sleep 4
for mot in avant455 agent455 retour455 dernier455; do juge "$(attendre a_lit $mot)" "rien n'est perdu : $mot"; done
A capture "$D/a-relance.png"
exit $faux
