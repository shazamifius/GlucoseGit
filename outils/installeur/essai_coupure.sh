#!/usr/bin/env bash
# **Une installation coupée laisse le Glucose d'avant, entier** (🐞 476), ici, sous Wine, en une minute.
#
#   bash outils/installeur/essai_coupure.sh [entiere|plein|montre|tue|tenu…]     (tous par défaut)
#
# entiere : rien ne la coupe, le nouveau est là. plein : le disque n'a pas la place du nouveau. montre : la
# même chose dans la fenêtre d'une vraie mise à jour (/P /R), qui le dit, puis rend le Glucose d'avant. tue : l'installeur est
# tué pendant qu'il écrit. tenu : un programme tient l'ancien sans le partager, au moment du remplacement.
# Une coupure de courant ne se joue pas ici : le nouveau est forcé sur le disque avant de prendre la place de l'ancien.
set -u
ici=$(cd "$(dirname "$0")" && pwd)
if [ -z "${DANS_L_ECRAN:-}" ]; then
  export DANS_L_ECRAN=1
  exec nix shell --inputs-from "$ici/../.." nixpkgs#{nsis,xvfb-run,xdotool,imagemagick} nixpkgs#wineWow64Packages.full -c bash "$0" "$@"
fi
export WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=" LANG=fr_FR.UTF-8
TAILLE=25165824

jouer() {
  local D=$1 cas=$2 P code=- p arguments=/S voulu=ancien vu reste=non
  export WINEPREFIX=$D/$cas; cp -a "$D/prefixe" "$WINEPREFIX"; P=$WINEPREFIX/drive_c/pose; mkdir "$P"
  # Un disque à lui, trop petit : la cible seule y vit.
  [[ "$cas" = plein || "$cas" = montre ]] && mount -t tmpfs -o size=20m plein "$P"
  cp "$D/ancien.exe" "$P/glucose.exe"
  [ "$cas" = montre ] && arguments="/P /R"
  [ "$cas" = tenu ] && { wine "$D/teneur.exe" > /dev/null 2>&1 & for _ in $(seq 100); do [ -e "$WINEPREFIX/drive_c/tient.txt" ] && break; sleep 0.1; done; }
  wine "$D/installeur.exe" $arguments /UPDATE '/D=C:\pose' > /dev/null 2>&1 & p=$!
  if [ "$cas" = tue ]; then
    # Le fichier en train de grandir, quel que soit son nom : tué à moitié écrit.
    code=$(python3 -I - "$P" "$TAILLE" <<'P'
import os, sys, time
dossier, taille = sys.argv[1], int(sys.argv[2])
fin = time.time() + 60
while time.time() < fin:
    for f in os.scandir(dossier):
        n = f.stat().st_size
        if 200_000 < n < taille:
            for p in filter(str.isdigit, os.listdir("/proc")):
                try:
                    notre = os.environ["WINEPREFIX"].encode() in open(f"/proc/{p}/environ", "rb").read()
                    if notre and open(f"/proc/{p}/comm").read() == "installeur.exe\n":
                        os.kill(int(p), 9)
                        print("tué à", os.stat(f.path).st_size); sys.exit()
                except OSError:
                    pass
print("jamais surpris")
P
)
  fi
  if [ "$cas" = montre ]; then
    for _ in $(seq 100); do xdotool search --name Glucose > /dev/null 2>&1 && break; sleep 0.1; done
    # L'erreur de NSIS, la page qui s'arrête, puis notre phrase : une touche chacune.
    sleep 2; for i in 1 2 3; do sleep 1; import -window root "$D/$i.png"; xdotool key Return; done
    for _ in $(seq 50); do [ -e "$WINEPREFIX/drive_c/relance.txt" ] && break; sleep 0.1; done
  fi
  for _ in $(seq 300); do kill -0 $p 2> /dev/null || break; sleep 0.2; done
  if kill -0 $p 2> /dev/null; then code="sans fin"; elif [ "$cas" != tue ]; then wait $p; code=$?; fi
  wineserver -k
  [ "$cas" = entiere ] && voulu=nouveau
  if cmp -s "$P/glucose.exe" "$D/faux.exe"; then vu=nouveau; elif cmp -s "$P/glucose.exe" "$D/ancien.exe"; then vu=ancien; else vu="abîmé"; fi
  [ -e "$P/glucose.exe.neuf" ] && reste=oui
  # Tué net, il ne peut rien ranger : le suivant écrase ce qui reste.
  # Ce que son code dit : posé, renoncé, ou tué à moitié écrit — tué net, il ne range rien, et le suivant écrase ce qui reste.
  local dit=non
  case "$cas $code" in "entiere 0" | "tue tué à"*) dit=oui ;; "plein "[1-9]* | "tenu "[1-9]*) [ $reste = non ] && dit=oui ;;
    "montre "[1-9]*) [ $reste = non ] && [ -e "$WINEPREFIX/drive_c/relance.txt" ] && dit=oui ;; esac
  if [ "$vu" = "$voulu" ] && [ $dit = oui ]; then
    echo "$cas : ok ($vu ; code $code ; reste à côté : $reste)"
  else
    echo "NON — $cas ($vu, attendu : $voulu ; code $code ; reste à côté : $reste)"; return 1
  fi
}
if [ "${1:-}" = --cas ]; then jouer "$2" "$3"; exit; fi

[ $# -gt 0 ] || set -- entiere plein montre tue tenu
D=$(mktemp -d); cp "$ici"/{attendre.nsh,glucose.ico,glucose.nsi} "$D"
head -c $TAILLE /dev/urandom > "$D/faux.exe"
# Le Gestionnaire de redémarrage, que Wine n'a pas : personne ne tient Glucose.
python3 -I - "$D" <<'P' || exit 2
import pathlib, sys
d = pathlib.Path(sys.argv[1])
a = d / "attendre.nsh"
t = a.read_text(encoding="utf-8")
i = t.index("!macro QuiTient ")
a.write_text(t[:i] + '!macro QuiTient premier second\n  StrCpy $R1 ""\n' + t[t.index("!macroend", i):], encoding="utf-8")
P
makensis -V1 -INPUTCHARSET UTF8 -DVERSION=2.0.9 -DVERSION_NUMERIQUE=2.0.9.0 "-DEXE=$D/faux.exe" "-DSORTIE=$D/installeur.exe" \
  "$D/glucose.nsi" || exit 2
# Celui qui tient l'ancien : ouvert sans rien partager, tant qu'on ne le tue pas.
cat > "$D/teneur.nsi" <<'P'
Unicode true
OutFile "teneur.exe"
SilentInstall silent
RequestExecutionLevel user
Section
  System::Call 'kernel32::CreateFileW(w "C:\pose\glucose.exe", i 0x80000000, i 0, p 0, i 3, i 0, p 0) p .r1'
  FileOpen $9 "C:\tient.txt" w
  FileClose $9
  Sleep 60000
SectionEnd
P
cat > "$D/ancien.nsi" <<'P'
Unicode true
OutFile "ancien.exe"
SilentInstall silent
RequestExecutionLevel user
Section
  FileOpen $9 "C:\relance.txt" w
  FileClose $9
SectionEnd
P
makensis -V1 "$D/teneur.nsi" && makensis -V1 "$D/ancien.nsi" || exit 2
WINEPREFIX=$D/prefixe xvfb-run -n 190 -s "-screen 0 800x600x24" bash -c 'wine wineboot --init > /dev/null 2>&1; wineserver -w'
fils=(); mauvais=0; n=190
# Chacun dans son écran, et dans son propre espace de montage : `plein` y monte son petit disque sans être administrateur.
for cas in "$@"; do n=$((n + 1)); unshare -Urm xvfb-run -n $n -s "-screen 0 800x600x24" bash "$0" --cas "$D" "$cas" & fils+=($!); done
for f in "${fils[@]}"; do wait "$f" || mauvais=1; done
rm -rf "$D"/{prefixe,entiere,plein,montre,tue,tenu,*.exe}; echo "images : $D"; exit $mauvais
