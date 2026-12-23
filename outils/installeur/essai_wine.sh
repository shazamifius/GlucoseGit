#!/usr/bin/env bash
# **La page d'attente de l'installeur, ici, sous Wine** : une minute, au lieu d'une vérification de GitHub.
#
#   bash outils/installeur/essai_wine.sh [annuler|anglais|liberer|delai…]     (tous par défaut, une image de chacun)
#
# Un programme « tient » Glucose tant que C:\tenu.txt existe : le Gestionnaire de redémarrage, que Wine n'a pas, est
# le seul remplacé. « anglais » annule comme « annuler », sur un Windows en anglais.
# Partout, la page doit nommer le bouton par le mot qu'il porte. Que Windows dise vraiment qui tient le fichier, `eprouver.ps1` le prouve sur GitHub.
set -u
ici=$(cd "$(dirname "$0")" && pwd)
if [ -z "${DANS_L_ECRAN:-}" ]; then
  export DANS_L_ECRAN=1
  exec nix shell --inputs-from "$ici/../.." nixpkgs#{nsis,xvfb-run,xdotool,imagemagick} nixpkgs#wineWow64Packages.full \
    -c bash "$0" "$@"
fi
# Un numéro par écran : `xvfb-run -a` donne le même à trois qui partent ensemble.
ecran() { local n=$1; shift; xvfb-run -n "$n" -s "-screen 0 800x600x24" "$@"; }
export WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=" LANG=fr_FR.UTF-8

# Un cas, dans son propre Windows et son propre écran : tous se jouent ensemble.
jouer() {
  local D=$1 cas=$2 local_ programme reportee tenu p code vu reporte=non patience=8 voulu="3 ancien"
  [ "$cas" = anglais ] && export LANG=en_US.UTF-8
  export WINEPREFIX=$D/$cas; cp -a "$D/prefixe" "$WINEPREFIX"
  local_=$(ls -d "$WINEPREFIX"/drive_c/users/*/ | grep -v Public | head -1)AppData/Local
  programme=$local_/Programs/Glucose; reportee=$local_/Glucose/mises-a-jour/reportee.txt; tenu=$WINEPREFIX/drive_c/tenu.txt
  mkdir -p "$programme" "$(dirname "$reportee")"
  echo ancien > "$programme/glucose.exe"; touch "$tenu"
  wine "$D/installeur.exe" /P /UPDATE > /dev/null 2>&1 & p=$!
  for _ in $(seq 100); do xdotool search --name Glucose > /dev/null 2>&1 && break; sleep 0.1; done
  sleep 1.5; import -window root "$D/$cas.png"
  timeout 20 wine "$D/lecteur.exe" > /dev/null 2>&1
  local page bouton; { IFS= read -r bouton; page=$(cat); } < <(iconv -f UTF-16LE -t UTF-8 "$WINEPREFIX/drive_c/dit.txt" | tr -d '\r')
  if [ -z "$bouton" ] || [[ "$page" != *"« $bouton »"* ]]; then
    echo "$cas : TOMBE (le bouton dit « $bouton », la page : $page)"; wineserver -k; return 1
  fi
  case $cas in
    # Le bouton, à sa place dans la fenêtre d'une installation.
    annuler | anglais) eval "$(xdotool getwindowgeometry --shell "$(xdotool search --name Glucose | tail -1)")"
             xdotool mousemove $((X + 446)) $((Y + 339)) click 1 ;;
    liberer) rm "$tenu"; voulu="0 nouveau" ;;
    delai) patience=36 ;;
  esac
  for _ in $(seq $((patience * 5))); do kill -0 $p 2>/dev/null || break; sleep 0.2; done
  if kill -0 $p 2>/dev/null; then code="sans fin"; else wait $p; code=$?; fi
  wineserver -k
  vu="$code $(cat "$programme/glucose.exe")"; [ -s "$reportee" ] && reporte=oui
  if [ "$vu" = "$voulu" ] && { [ "$cas" = liberer ] || [ $reporte = oui ]; }; then
    echo "$cas : ok ($vu ; « $bouton » ; reporté : $reporte)"
  else
    echo "$cas : TOMBE ($vu, attendu : $voulu ; reporté : $reporte)"; return 1
  fi
}
if [ "${1:-}" = --cas ]; then jouer "$2" "$3"; exit; fi

[ $# -gt 0 ] || set -- annuler anglais liberer delai
D=$(mktemp -d); cp "$ici"/{attendre.nsh,glucose.ico,glucose.nsi} "$D"; echo nouveau > "$D/faux.exe"
python3 -I - "$D/attendre.nsh" <<'P' || exit 2
import sys
chemin = sys.argv[1]
texte = open(chemin, encoding="utf-8").read()
debut = texte.index("!macro QuiTient ")
fin = texte.index("!macroend", debut)
faux = """!macro QuiTient premier second
  StrCpy $R1 ""
  ${If} ${FileExists} "C:\\tenu.txt"
    StrCpy $R1 "Un programme d'épreuve"
  ${EndIf}
"""
open(chemin, "w", encoding="utf-8").write(texte[:debut] + faux + texte[fin:])
P
makensis -V1 -INPUTCHARSET UTF8 -DVERSION=2.0.9 -DVERSION_NUMERIQUE=2.0.9.0 "-DEXE=$D/faux.exe" "-DSORTIE=$D/installeur.exe" \
  "$D/glucose.nsi" || exit 2
# Ce que la page dit, lu dans la fenêtre : le mot du bouton 2 (IDCANCEL), puis la phrase.
cat > "$D/lecteur.nsi" <<'P'
Unicode true
OutFile "lecteur.exe"
SilentInstall silent
RequestExecutionLevel user
!include LogicLib.nsh
Section
  FindWindow $0 "#32770"
  GetDlgItem $1 $0 2
  System::Call 'user32::GetWindowText(p r1, t .r2, i 512)'
  FileOpen $9 "C:\dit.txt" w
  FileWriteUTF16LE $9 "$2$\n"
  FindWindow $3 "#32770" "" $0
  StrCpy $4 0
  ${Do}
    FindWindow $4 "Static" "" $3 $4
    ${If} $4 = 0
      ${ExitDo}
    ${EndIf}
    System::Call 'user32::GetWindowText(p r4, t .r2, i 512)'
    FileWriteUTF16LE $9 "$2$\n"
  ${Loop}
  FileClose $9
SectionEnd
P
makensis -V1 "$D/lecteur.nsi" || exit 2
WINEPREFIX=$D/prefixe ecran 90 bash -c 'wine wineboot --init > /dev/null 2>&1; wineserver -w'
fils=(); mauvais=0; n=90
for cas in "$@"; do n=$((n + 1)); ecran $n bash "$0" --cas "$D" "$cas" & fils+=($!); done
for f in "${fils[@]}"; do wait "$f" || mauvais=1; done
rm -rf "$D"/{prefixe,annuler,anglais,liberer,delai}; echo "images : $D"; exit $mauvais
