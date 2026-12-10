#!/usr/bin/env bash
# L'épreuve de la garde `piloter.sh differents` (10/12) : deux essais lancés avec deux binaires DIFFÉRENTS
# passent ; deux essais du même binaire sont refusés. Joue deux pilotes (~20 s chacun). Sabotage attendu :
# rendre `GLUCOSE_EXE=` ignoré (le défaut d'origine) fait refuser aussi le premier cas — l'épreuve tombe.
# Usage : essai_binaires.sh <binaireA> <binaireB>   (deux binaires qui diffèrent)
set -u
ici=$(cd "$(dirname "$0")" && pwd); a=$1; b=$2
t=$(mktemp -d /tmp/gp.essai.XXXXXX); echec=0
jouer() { # jouer <exe> <dossier>
  mkdir -p "$t/m$2/state/glucose/brouillons" "$t/s$2"
  bash "$ici/piloter.sh" demarrer "$t/m$2" "$t/s$2" GLUCOSE_EXE="$1" >/dev/null 2>&1
  for _ in $(seq 120); do [ -s "$t/s$2/binaire.sha256" ] && break; sleep 0.5; done
  bash "$ici/piloter.sh" arreter >/dev/null 2>&1; sleep 2
}
jouer "$a" 1; jouer "$b" 2; jouer "$a" 3
if bash "$ici/piloter.sh" differents "$t/s1" "$t/s2" >/dev/null 2>&1; then echo "ok   deux binaires différents : accepté"; else echo "ÉCHEC deux binaires différents : refusé"; echec=1; fi
if bash "$ici/piloter.sh" differents "$t/s1" "$t/s3" >/dev/null 2>&1; then echo "ÉCHEC le même binaire deux fois : accepté"; echec=1; else echo "ok   le même binaire deux fois : refusé"; fi
rm -rf "$t"; exit $echec
