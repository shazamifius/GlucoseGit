#!/usr/bin/env bash
# L'épreuve de `piloter.sh porte` (🐞 70) : la garde refuse la prise de son vrai Glucose, par chemin
# direct, par `..` ou par un lien, et laisse passer celle du pilote. Sans Glucose ni compositeur :
# un faux `glucose` écrit la prise qu'il a reçue.
set -u
ici=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d /tmp/gp.essai.XXXXXX) || exit 2
reel=/run/user/$(id -u)
mkdir -p "$t/bin" "$t/etat"
printf '#!/bin/sh\necho "prise=$XDG_RUNTIME_DIR verbe=$*"\n' > "$t/bin/glucose"; chmod +x "$t/bin/glucose"
bon=$(mktemp -d /tmp/gp.XXXXXX); ln -s "$reel" "$t/lien"
echec=0
essai() { # essai <nom> <compo> <attendu : ok|refus>
  echo "$2" > "$t/etat/compo"
  sortie=$(PATH="$t/bin:$PATH" PILOTE_ETAT="$t/etat" bash "$ici/piloter.sh" porte deplacer x 1 y 2>&1); code=$?
  if [ "$3" = ok ] && [ $code -eq 0 ] && [ "$sortie" = "prise=$2 verbe=deplacer x 1 y" ]; then echo "ok   $1"
  elif [ "$3" = refus ] && [ $code -ne 0 ] && ! printf '%s' "$sortie" | grep -q "prise="; then echo "ok   $1"
  else echo "ÉCHEC $1 (code $code) : $sortie"; echec=1; fi
}
essai "la prise du Glucose installé est refusée" "$reel" refus
essai "un chemin qui y mène par .. est refusé" "$bon/../../run/user/$(id -u)" refus
essai "un lien qui y mène est refusé" "$t/lien" refus
essai "un dossier hors /tmp/gp.* est refusé" "$HOME" refus
essai "la vraie prise du pilote passe" "$bon" ok
# 🐞 73 : une prise sans réponse (un Glucose qui attend une question, une prise morte) échoue en clair
# après le délai, au lieu d'attendre sans fin.
printf '#!/bin/sh\nsleep 30\n' > "$t/bin/glucose"
echo "$bon" > "$t/etat/compo"; rm -f "$t/etat/porte_autorisee"
debut=$(date +%s)
sortie=$(PORTE_DELAI=2 PORTE_AUTORISE_APRES=60 PATH="$t/bin:$PATH" PILOTE_ETAT="$t/etat" bash "$ici/piloter.sh" porte lire 2>&1); code=$?
duree=$(( $(date +%s) - debut ))
if [ $code -eq 124 ] && [ $duree -le 6 ] && printf '%s' "$sortie" | grep -q "aucune réponse en 2 s"; then echo "ok   une prise sans réponse échoue en clair après le délai"
else echo "ÉCHEC prise sans réponse (code $code, ${duree} s) : $sortie"; echec=1; fi
rm -rf "$t" "$bon"
exit $echec
