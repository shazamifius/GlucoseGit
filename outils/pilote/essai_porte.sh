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
essai "la prise de son Glucose est refusée" "$reel" refus
essai "un chemin qui y mène par .. est refusé" "$bon/../../run/user/$(id -u)" refus
essai "un lien qui y mène est refusé" "$t/lien" refus
essai "un dossier hors /tmp/gp.* est refusé" "$HOME" refus
essai "la vraie prise du pilote passe" "$bon" ok
rm -rf "$t" "$bon"
exit $echec
