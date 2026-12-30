#!/usr/bin/env bash
# **Piloter le vrai Glucose dans un compositeur sans écran** (fiche 99) : de vrais clics (un pointeur
# virtuel persistant, `pointeur.py` et `protocole.py`), de vraies frappes (`wtype`, un clavier virtuel Wayland), des
# captures (`grim`). Rien ne se voit à l'écran, rien ne prend son focus. Le banc hors écran
# (`outils/banc_hors_ecran.sh`) ne joue que des commandes ; celui-ci joue la main.
#
#   bash outils/pilote/piloter.sh demarrer <maison> <sortie> [VAR=valeur…]
#        (le document : le dernier brouillon de <maison>/state/glucose/brouillons ; jamais le sien)
#   bash outils/pilote/piloter.sh clic|maj-clic|double|droit|aller <x> <y>
#   bash outils/pilote/piloter.sh aller-juste <x> <y>   (des coordonnées à virgule, au 256e de pixel)
#   bash outils/pilote/piloter.sh viser <x> <y> <largeur> <hauteur> <nw|ne|sw|se|centre>   (le coin d'une boîte du monde, par la caméra de la trace : GLUCOSE_PERF=1)
#   bash outils/pilote/piloter.sh languette <ouvrir|creer|revenir|partager|minimiser|etirer|classique>   (une languette du rideau en focus, à la place que l'application calcule pour son clic : GLUCOSE_PERF=1)
#   bash outils/pilote/piloter.sh maj-tenir|ctrl-tenir <ms>   (Maj ou Ctrl tenu, en fond, pour les ordres qui suivent)
#   bash outils/pilote/piloter.sh tenir <alt,shift,ctrl…> <ms>   (plusieurs modificateurs tenus ensemble, en fond)
#        Piège payé (🐞 128) : le clavier virtuel met du temps à naître — un appui 0,5 s après `*-tenir` se
#        perd en entier (ni la touche, ni l'appui) ; attendre 1,5 s de plus avant `presser`.
#   bash outils/pilote/piloter.sh presser|relacher|milieu-presser|milieu-relacher|droit-presser|droit-relacher
#   bash outils/pilote/piloter.sh glisser <x0> <y0> <x1> <y1> <ms> <hz>   (la main se déplace, à la cadence d'une
#        souris, SANS presser aucun bouton : un glisser se presse avant — presser, milieu-presser — et se
#        relâche après ; 🐞 169, fiche 401 : « le déplacement au clic molette » écrit ici a fait croire la vue figée)
#   bash outils/pilote/piloter.sh molette <crans> [<ms>]   (négatif : on zoome ; positif : on dézoome)
#   bash outils/pilote/piloter.sh pave <pixels> <n> [<ms>]   (le pavé tactile : n petits défilements au doigt, sans cran)
#   « glisser » et « molette » rendent la main tout de suite : le pointeur joue le geste pendant
#   que le script continue — attendre sa durée avant l'ordre suivant (un « relacher » trop tôt
#   lâche au milieu du geste).
#   bash outils/pilote/piloter.sh taper <texte> | touche <nom> | ctrl <t> | alt <t> | maj <t> | altmaj <t> | ctrlmaj <t>
#   bash outils/pilote/piloter.sh porte <verbe glucose> <arguments>   (écrire dans le Glucose du PILOTE, jamais le sien : refuse toute prise hors /tmp/gp.*)
#   bash outils/pilote/piloter.sh capture <f.png> ["x,y LxH"|moitie] | filmer <f.mkv> <secondes> | arreter
#   bash outils/pilote/piloter.sh differents <sortieA> <sortieB>   (refuse une comparaison dont les deux essais ont lancé le même binaire)
#   bash outils/pilote/piloter.sh presse-lire | presse-ecrire <texte> | presse-image <f.png> | presse-fichiers <chemin> [<chemin>…]
#        (le presse-papiers de son compositeur ; `presse-fichiers` : des fichiers ou des dossiers copiés,
#        comme dans un gestionnaire de fichiers — `Ctrl+V` les pose comme un dépôt)
#
# **Un sélecteur de fichier** (Exporter, Ouvrir…) passe par le portail de sa vraie session, hors de la
# capture. Pour l'essayer ici : `demarrer … DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part` — sans
# portail, Glucose pose sa question, où l'on tape le chemin (`taper`, puis `touche Return` ;
# decisions/23, étape 3) ; l'extension choisit le format. Le vrai portail : fiche 393 § 2.
#
# **Glucose n'a pas de réseau ici** : une copie d'un vrai document, ouverte avec le réseau, rejoindrait ses salles et chercherait
# ses adresses. Nommer un relais (`demarrer … GLUCOSE_RELAIS=http://127.0.0.1:…`) le rend ; sinon `PILOTE_RESEAU=oui`, pour un
# essai qui en a besoin. La première ligne de sa sortie dit lequel des deux.
#
# `PILOTE_ETAT=<dossier>` (par défaut /tmp/glucose-pilote) : l'état d'un pilote — deux dossiers, deux
# Glucose à la fois, chacun dans son compositeur (le canevas partagé, fiche 117).
#
# `PILOTE_COMPOSITEUR=niri … demarrer` (fiche 100 § 10) : Glucose dans un vrai niri — le compositeur de son
# VivoBook —, imbriqué dans ce sway sans écran (`niri.kdl`, mêmes coordonnées que sway seul).
# Le pointeur, le clavier, les captures et `prise` vont alors à niri.
#
# `PILOTE_ECRAN=1080x2400` : la taille de l'écran (1920x1080 par défaut) ; `PILOTE_ECHELLE=2.75` :
# son échelle (1 par défaut) — sous sway comme sous niri. Un téléphone (le moto g54) : 1080x2400
# à 2,75 ; le plus ancien de ses testeurs (le Redmi 9) : 720x1600 à 2. Les coordonnées restent
# celles de la capture, en pixels de l'écran.
#
# `PILOTE_HZ=164.958` : la fréquence de l'écran (60 par défaut), pour ce qui dépend de ses battements (🐞 459).
#
# Pièges payés (fiche 99 § 1) : sway sans écran n'a aucun périphérique — ses commandes de curseur
# bougent un curseur que nul client ne reçoit ; le pointeur virtuel doit vivre AVANT Glucose et
# entre deux ordres. `wtype` perd la première touche : une pause d'amorce (`-s 300`). Glucose
# s'ouvre en 1440 × 900 puis sway le pose à 1920 × 1080 : les coordonnées sont celles de la capture.
set -u
racine=$(cd "$(dirname "$0")/../.." && pwd)
ici=$(cd "$(dirname "$0")" && pwd)
etat=${PILOTE_ETAT:-/tmp/glucose-pilote}

outil() { nix build --inputs-from "$racine" "nixpkgs#$1" --print-out-paths --no-link 2>/dev/null | head -1; }
python_wl() {
  nix build --impure --print-out-paths --no-link --expr \
    '(import (builtins.getFlake "nixpkgs") {}).python3.withPackages (p: [p.pywayland])' 2>/dev/null
}
compo() { cat "$etat/compo"; }
# La prise Wayland où vit Glucose : celle de sway, ou celle de niri imbriqué.
prise() { cat "$etat/prise" 2>/dev/null || echo wayland-1; }
wl() { local c; c=$(compo); env -u SWAYSOCK -u NIRI_SOCKET XDG_RUNTIME_DIR="$c" WAYLAND_DISPLAY="$(prise)" "$@"; }
# Un ordre au pointeur, par son tuyau. Borné : un tuyau sans lecteur (le pointeur mort) figerait
# l'écriture pour toujours — et le banc entier avec elle (fiche 100 § 10).
ordre() {
  local texte; texte=$(printf "$@")
  timeout 5 bash -c 'printf "%s\n" "$1" > "$2"' _ "$texte" "$etat/pointeur" ||
    echo "le pointeur ne répond plus ($texte)" >&2
}
# **Les processus d'un pilote** (cinq binaires restés vivants après `arreter` avaient
# faussé une mesure) : ceux dont l'environnement porte `XDG_RUNTIME_DIR=<le dossier /tmp/gp.* du pilote>` —
# sway, le pointeur, Glucose, ses enveloppes. Jamais le Glucose installé : son XDG_RUNTIME_DIR est /run/user/….
vivants_de() { # vivants_de <dossier /tmp/gp.*> : un pid par ligne
  case "$1" in /tmp/gp.*) ;; *) return 0 ;; esac
  local d p
  for d in /proc/[0-9]*; do
    p=${d#/proc/}; [ "$p" = "$$" ] && continue
    { tr '\0' '\n' < "$d/environ" | grep -qx "XDG_RUNTIME_DIR=$1" && echo "$p"; } 2>/dev/null
  done
}
# Les tuer : SIGTERM, jusqu'à 5 s d'attente, puis SIGKILL, puis la vérification qu'aucun ne vit (sinon, code 1).
tuer_vivants() { # tuer_vivants <dossier>
  local pids; pids=$(vivants_de "$1" | tr '\n' ' ')
  [ -n "$pids" ] || return 0
  kill $pids 2>/dev/null
  for _ in $(seq 25); do [ -z "$(vivants_de "$1")" ] && return 0; sleep 0.2; done
  # Plusieurs fois : ce qu'un processus lance entre le relevé et sa mort n'est pas dans le relevé.
  for _ in $(seq 10); do
    pids=$(vivants_de "$1" | tr '\n' ' '); [ -n "$pids" ] || return 0
    kill -9 $pids 2>/dev/null; sleep 0.2
  done
  [ -z "$(vivants_de "$1")" ] || { echo "arreter : des processus du pilote vivent encore : $(vivants_de "$1" | tr '\n' ' ')" >&2; return 1; }
}

wtype_() { wl "$(cat "$etat/wtype")" "$@"; }

case "${1:-}" in
consentir)
  # **L'accord des agents pour le Glucose de CE pilote** (🐞 73, la voie prévue) : le document que le
  # pilote ouvrira (le dernier brouillon de sa maison) est écrit dans SON agents-toujours.txt — jamais
  # ailleurs : refusé si le dossier d'état résolu est celui de l'utilisateur (~/.local/state/glucose).
  maison=$2
  dossier=$(realpath -m -- "$maison/state/glucose")
  vrai=$(realpath -m -- "${XDG_STATE_HOME:-$HOME/.local/state}/glucose")
  case "$dossier" in
  "$vrai"|"$vrai"/*|"$HOME/.local/state/glucose"|"$HOME/.local/state/glucose"/*)
    echo "consentir : refusé — $dossier est le dossier de Glucose de l'utilisateur" >&2; exit 1 ;;
  esac
  # Le document qu'il rouvrira : celui que nomme `dernier-document.txt` s'il existe (une copie
  # d'un document nommé, hors des brouillons), sinon le dernier brouillon.
  doc=$(cat "$dossier/brouillons/dernier-document.txt" 2>/dev/null)
  [ -f "$doc" ] || doc=$(ls -t "$dossier"/brouillons/*.glucose 2>/dev/null | head -1)
  if [ -z "$doc" ]; then
    echo "consentir : aucun brouillon dans $dossier/brouillons — sans document, l'accord ne se retient pas (la porte échouera au délai)" >&2; exit 0
  fi
  mkdir -p "$dossier"
  realpath -- "$doc" > "$dossier/agents-toujours.txt" ;;
demarrer)
  # Absolue (17/12) : Glucose se lance depuis la racine du dépôt, une maison relative y tombait.
  maison=$(realpath -m -- "$2"); sortie=$3; shift 3
  # Un pilote d'avant qui vit encore : refusé (on n'en empile pas ; `arreter` d'abord).
  if [ -s "$etat/compo" ] && [ -n "$(vivants_de "$(cat "$etat/compo")")" ]; then
    echo "demarrer : un pilote vit encore ($(cat "$etat/compo")) — piloter.sh arreter d'abord" >&2; exit 1
  fi
  # Un pilote mesure et regarde : les singes de jour lui cèdent la place (fiche 460).
  principal=$(git -C "$ici" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)
  joueur="${principal%/.git}/outils/relais/nuit.py"
  [ -f "$joueur" ] && python3 -I "$joueur" arreter
  mkdir -p "$etat" "$sortie" "$maison/state/glucose"
  sortie=$(cd "$sortie" && pwd)
  echo "$sortie" > "$etat/sortie"
  realpath -m -- "$maison" > "$etat/maison"
  sway=$(outil sway)/bin; py=$(python_wl)/bin/python3
  echo "$(outil wtype)/bin/wtype" > "$etat/wtype"
  bash "$0" consentir "$maison"
  accord="$maison/state/glucose/telemetrie.txt"
  [ -e "$accord" ] || printf 'envoyer=non\nvue=oui\ninstallation=%032x\n' 3 > "$accord"
  c=$(mktemp -d /tmp/gp.XXXXXX); echo "$c" > "$etat/compo"
  # Le gardien, dans sa propre session : la commande qui a lancé ce pilote peut être coupée, lui non.
  setsid bash "$0" garder "$c" $$ > /dev/null 2>&1 < /dev/null &
  ecran=${PILOTE_ECRAN:-1920x1080}; k=${PILOTE_ECHELLE:-1}
  echo "$ecran" > "$etat/ecran"
  # Sous niri, c'est lui qui porte l'échelle ; sway, son hôte, reste à 1.
  [ "${PILOTE_COMPOSITEUR:-sway}" = niri ] && k_sway=1 || k_sway=$k
  printf 'output HEADLESS-1 resolution %s@%sHz scale %s\ndefault_border none\n' "$ecran" "${PILOTE_HZ:-60}" "$k_sway" > "$c/sway.conf"
  # PILOTE_DETAIL=1 : le journal détaillé de sway (focus, grabs) et chaque message qu'il échange avec
  # ses clients (WAYLAND_DEBUG=server), dans compositeur.txt.
  env -u WAYLAND_DISPLAY -u DISPLAY -u NIRI_SOCKET -u SWAYSOCK XDG_RUNTIME_DIR="$c" \
    ${PILOTE_DETAIL:+WAYLAND_DEBUG=server} \
    WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 "$sway/sway" ${PILOTE_DETAIL:+-d} -c "$c/sway.conf" \
    > "$sortie/compositeur.txt" 2>&1 &
  echo $! > "$etat/sway.pid"
  for _ in $(seq 100); do [ -S "$c/wayland-1" ] && break; sleep 0.1; done
  echo wayland-1 > "$etat/prise"
  if [ "${PILOTE_COMPOSITEUR:-sway}" = niri ]; then
    sed "s/@ECHELLE@/$k/" "$ici/niri.kdl" > "$c/niri.kdl"
    env -u DISPLAY -u NIRI_SOCKET -u SWAYSOCK XDG_RUNTIME_DIR="$c" WAYLAND_DISPLAY=wayland-1 \
      "$(outil niri)/bin/niri" -c "$c/niri.kdl" > "$sortie/niri.txt" 2>&1 &
    echo $! > "$etat/niri.pid"
    for _ in $(seq 150); do [ -S "$c/wayland-2" ] && break; sleep 0.1; done
    echo wayland-2 > "$etat/prise"
    # **La prise de niri, pour Glucose** (🐞 106, 11/12) : sans elle, `niri msg` ne trouve pas ce niri, et le
    # mode référence n'y peut rien essayer. Celle de sa vraie session reste retirée : jamais la sienne.
    for _ in $(seq 50); do niri_prise=$(ls "$c"/niri.wayland-2.*.sock 2>/dev/null | head -1); [ -n "$niri_prise" ] && break; sleep 0.1; done
  fi
  rm -f "$etat/pointeur"
  wl env PILOTE_ECRAN="$ecran" "$py" "$ici/pointeur.py" "$etat/pointeur" > "$sortie/pointeur.txt" 2>&1 &
  echo $! > "$etat/pointeur.pid"
  for _ in $(seq 100); do [ -p "$etat/pointeur" ] && break; sleep 0.1; done
  # Le cadrage attend que sway ait posé la fenêtre à sa taille : sinon la scène est décalée.
  # `PILOTE_SCENARIO` : un autre scénario (\n pour les sauts de ligne) — `3 voler <x> <y> <échelle>` amène la
  # caméra où l'on veut (vue.x, vue.y : l'écran = monde × échelle + vue), sans panoramique à la main (10/12).
  printf "${PILOTE_SCENARIO:-3 tout-cadrer\\n1200 quitter\\n}" > "$etat/scenario.txt"
  exe=${GLUCOSE_EXE:-$racine/target/essai/glucose-desktop}
  # **`GLUCOSE_EXE=<binaire>` passé en argument compte aussi** (10/12) : il n'était lu que dans l'environnement
  # du script, et les essais « deux binaires en alternance » lançaient toujours le même (fiche 304).
  for a in "$@"; do case $a in GLUCOSE_EXE=*) exe=${a#GLUCOSE_EXE=} ;; esac; done
  (cd "$racine" && realpath "$exe") > "$etat/programme"   # la porte parle par ce même programme
  # Un réseau vide à lui, sous son propre nom : les prises du compositeur et du bus sont des fichiers, elles restent.
  reseau=${PILOTE_RESEAU:-${GLUCOSE_RELAIS:+oui}}
  for a in "$@"; do case $a in PILOTE_RESEAU=*) reseau=${a#PILOTE_RESEAU=}; break ;; GLUCOSE_RELAIS=?*) reseau=oui ;; esac; done
  coupe=(unshare --map-current-user --net --); [ "$reseau" = oui ] && coupe=()
  if [ "$reseau" != oui ] && ! "${coupe[@]}" true; then echo "demarrer : le réseau ne se coupe pas ici, rien n'est lancé" >&2; bash "$0" arreter; exit 1; fi
  echo "$reseau" > "$etat/reseau"
  echo "pilote : $([ "$reseau" = oui ] && echo "avec le réseau" || echo "sans réseau")" > "$sortie/sortie.txt"
  (cd "$racine" && nix develop "$racine" --no-write-lock-file -c env -u DISPLAY -u NIRI_SOCKET \
    ${niri_prise:+NIRI_SOCKET="$niri_prise"} HOME="$maison" XDG_RUNTIME_DIR="$c" WAYLAND_DISPLAY="$(prise)" XDG_DATA_HOME="$maison/data" \
    XDG_STATE_HOME="$maison/state" XDG_CONFIG_HOME="$maison/config" XDG_CACHE_HOME="$maison/cache" \
    GLUCOSE_MISE_A_JOUR=non GLUCOSE_SCENARIO="$etat/scenario.txt" "$@" "${coupe[@]}" "$exe" \
    >> "$sortie/sortie.txt" 2>&1; echo "CODE $?" >> "$sortie/sortie.txt") &
  echo $! | tee "$c/glucose.pid" > "$etat/glucose.pid"
  # **L'empreinte du binaire qui tourne vraiment** (sha256 de /proc/<pid>/exe, le processus lancé, pas
  # l'argument reçu) : `differents` s'en sert pour refuser un essai « deux binaires » qui n'en lance qu'un
  # (le 10/12, GLUCOSE_EXE était ignoré et chaque comparaison jouait le même binaire deux fois).
  rm -f "$sortie/binaire.sha256"
  (for _ in $(seq 300); do
     pid=$(pgrep -n -f -- "^$exe( |\$)")
     [ -n "$pid" ] && [ -r "/proc/$pid/exe" ] && { sha256sum < "/proc/$pid/exe" | cut -d' ' -f1 > "$sortie/binaire.sha256.tmp" && mv "$sortie/binaire.sha256.tmp" "$sortie/binaire.sha256"; break; }
     sleep 0.2
   done) &
  ;;
# **Un compositeur ne survit pas à son Glucose** : `garder <dossier> <pid de demarrer>` attend la fin de l'un, puis de
# l'autre, et emporte ce qui reste. Trois compositeurs vides, nés de commandes coupées, avaient tourné des heures.
garder)
  while kill -0 "$3" 2>/dev/null; do sleep 0.5; done
  glucose=$(cat "$2/glucose.pid" 2>/dev/null)
  while [ -n "$glucose" ] && kill -0 "$glucose" 2>/dev/null; do sleep 0.5; done
  tuer_vivants "$2" && case "$2" in /tmp/gp.*) rm -rf "$2" ;; esac ;;
# `differents <sortieA> <sortieB>` : les deux essais ont-ils lancé deux binaires différents ? Sinon, le dit et sort en 1.
differents)
  a=$2/binaire.sha256; b=$3/binaire.sha256
  if [ ! -s "$a" ] || [ ! -s "$b" ]; then echo "differents : une empreinte manque ($a, $b) — l'essai n'a pas lancé de binaire" >&2; exit 1; fi
  if [ "$(cat "$a")" = "$(cat "$b")" ]; then echo "differents : les deux essais ont lancé LE MÊME binaire ($(cut -c1-12 "$a")) — la comparaison ne prouve rien" >&2; exit 1; fi
  echo "differents : $(cut -c1-12 "$a") et $(cut -c1-12 "$b")" ;;
clic) ordre 'aller %s %s\npresser\nrelacher\n' "$2" "$3" ;;
# Maj tenu par le clavier virtuel le temps du clic du pointeur : le compositeur donne au client
# les modificateurs du dernier clavier, donc le clic arrive avec Maj.
maj-clic) wtype_ -M shift -s 1500 -m shift & sleep 0.5; ordre 'aller %s %s\npresser\nrelacher\n' "$2" "$3"; wait ;;
# Maj tenu <ms> par le clavier virtuel, en fond : les ordres du pointeur qui suivent (presser,
# glisser, relacher) arrivent avec Maj — le glisser sur un axe (fiche 228).
maj-tenir) (wtype_ -M shift -s "$2" -m shift &) ; sleep 0.5 ;;
ctrl-tenir) (wtype_ -M ctrl -s "$2" -m ctrl &) ; sleep 0.5 ;;
tenir) # tenir alt,shift <ms> : plusieurs modificateurs à la fois (🐞 128 : Alt, Alt+Maj sur un coin)
  presse=(); lache=(); for m in ${2//,/ }; do presse+=(-M "$m"); lache=(-m "$m" "${lache[@]}"); done
  (wtype_ "${presse[@]}" -s "$3" "${lache[@]}" &) ; sleep 0.5 ;;
double) ordre 'aller %s %s\npresser\nrelacher\npresser\nrelacher\n' "$2" "$3" ;;
droit) ordre 'aller %s %s\ndroit\n' "$2" "$3" ;;
# Deux mouvements : le premier ordre après le démarrage n'arrive pas à Glucose (le curseur reste où il était, et la molette zoome vers lui) — vu le 09/12, fiche 299.
viser) # viser <x> <y> <largeur> <hauteur> <nw|ne|sw|se|centre> : le coin d'une boîte du monde (GLUCOSE_PERF=1)
  p=$(python3 "$ici/viser.py" "$(cat "$etat/sortie")/sortie.txt" "$2" "$3" "$4" "$5" "$6") || exit 1
  echo "$p"; bash "$0" aller $p ;;
languette) # languette <ouvrir|creer|revenir|partager|minimiser|etirer|classique> : y aller, par la place que l'application calcule (GLUCOSE_PERF=1)
  p=$(python3 "$ici/viser.py" "$(cat "$etat/sortie")/sortie.txt" languette "$2") || exit 1
  echo "$p"; bash "$0" aller $p ;;
aller) ordre 'aller %s %s\n' "$(($2 + 1))" "$3"; sleep 0.3; ordre 'aller %s %s\n' "$2" "$3" ;;
presser) ordre 'presser\n' ;;
relacher) ordre 'relacher\n' ;;
aller-juste) ordre 'aller-juste %s %s\n' "$2" "$3" ;;
milieu-presser) ordre 'milieu-presser\n' ;;
droit-presser) ordre 'droit-presser\n' ;;
droit-relacher) ordre 'droit-relacher\n' ;;
milieu-relacher) ordre 'milieu-relacher\n' ;;
glisser) ordre 'glisser %s %s %s %s %s %s\n' "$2" "$3" "$4" "$5" "$6" "$7" ;;
molette) ordre 'molette %s %s\n' "$2" "${3:-80}" ;;
pave) ordre 'pave %s %s %s\n' "$2" "$3" "${4:-16}" ;;
taper) wtype_ -s 300 -d 40 -- "$2" ;;
touche) wtype_ -s 300 -k "$2" ;;
ctrl) wtype_ -s 300 -M ctrl -k "$2" -m ctrl ;;
alt) wtype_ -s 300 -M alt -k "$2" -m alt ;;
maj) wtype_ -s 300 -M shift -k "$2" -m shift ;;
altmaj) wtype_ -s 300 -M alt -M shift -k "$2" -m shift -m alt ;;
ctrlmaj) wtype_ -s 300 -M ctrl -M shift -k "$2" -m shift -m ctrl ;;
# **La seule main d'écriture d'une session de code, et seulement sur le Glucose du pilote** (sa
# décision du 10/12, 01 h 14 ; 🐞 70). `porte <verbe glucose> <arguments>` lance `glucose` avec la prise
# de ce pilote, et refuse net si la prise résolue (`realpath`, liens et `..` suivis) n'est pas un
# dossier sous /tmp/gp.* — ou si c'est celle de son vrai Glucose (/run/user/…). La garde du crochet
# (`loi.py`) ne change pas : `piloter.sh porte deplacer` ne contient pas « glucose deplacer ».
porte)
  shift
  [ $# -ge 1 ] || { echo "porte : un verbe glucose est attendu" >&2; exit 2; }
  prise_voulue=$(compo 2>/dev/null) || { echo "porte : aucun pilote démarré" >&2; exit 1; }
  prise_reelle=$(realpath -e -- "$prise_voulue" 2>/dev/null) ||
    { echo "porte : la prise du pilote ($prise_voulue) n'existe pas" >&2; exit 1; }
  case "$prise_reelle" in
  /run/user/* | /run/user)
    echo "porte : refusé — $prise_reelle est la prise de ton Glucose, pas celle du pilote" >&2; exit 1 ;;
  /tmp/gp.*/* | /tmp/gp.*/)
    echo "porte : refusé — $prise_reelle n'est pas un dossier de prise du pilote" >&2; exit 1 ;;
  /tmp/gp.*) ;;
  *) echo "porte : refusé — $prise_reelle n'est pas sous /tmp/gp.*" >&2; exit 1 ;;
  esac
  [ -d "$prise_reelle" ] || { echo "porte : refusé — $prise_reelle n'est pas un dossier" >&2; exit 1; }
  # 🐞 73 (10/12) : un Glucose neuf demande « Un agent veut travailler ici » à son premier appel d'outil, et
  # l'appel attend la réponse : sur l'écran sans personne, il attendait sans fin. L'accord du pilote
  # est écrit au démarrage dans SON dossier maison (`consentir`, la voie prévue : agents-toujours.txt) ;
  # et jamais d'attente sans fin : un délai, un échec en clair.
  delai=${PORTE_DELAI:-30}
  # 🐞 112 (11/12) : `glucose` qui ne trouve personne sur la prise lance Glucose — avec SON dossier
  # (HOME n'était pas celui du pilote) : un appel trop tôt après `demarrer` a ouvert un second
  # Glucose dans le compositeur du pilote, qui a laissé un brouillon dans son dossier, et la relance
  # suivante du Glucose installé a rouvert ce brouillon à la place de son document. La porte prend
  # désormais la maison du pilote entière : même lancé, ce Glucose-là vit chez le pilote.
  maison=$(cat "$etat/maison" 2>/dev/null)
  case "$maison" in
  "") echo "porte : la maison du pilote est inconnue (redémarrer le pilote)" >&2; exit 1 ;;
  "$HOME" | "$HOME/.local"*) echo "porte : refusé — la maison du pilote est la tienne" >&2; exit 1 ;;
  esac
  # Appelé trop tôt, ce programme ne trouvait personne et ouvrait lui-même un second Glucose, sur la même copie.
  for _ in $(seq "$((delai * 5))"); do [ -S "$prise_reelle/glucose-agents.sock" ] && break; sleep 0.2; done
  [ -S "$prise_reelle/glucose-agents.sock" ] ||
    { echo "porte : le Glucose du pilote n'écoute pas après ${delai} s ; rien n'est lancé à sa place" >&2; exit 1; }
  # Le programme lui-même, pas la commande `glucose` : elle cherche le dépôt sous HOME. Ses
  # bibliothèques, comme elle les prend (le profil du dépôt).
  # Sans le réseau si son pilote n'en a pas : appelé trop tôt, ce programme ouvre lui-même la copie.
  coupe=(unshare --map-current-user --net --); [ "$(cat "$etat/reseau" 2>/dev/null)" = oui ] && coupe=()
  profil="$HOME/.local/share/glucose-depot/environnement"; bibs=
  [ -e "$profil" ] && bibs=$(bash "$racine/outils/bibliotheques.sh" "$profil")
  env HOME="$maison" XDG_DATA_HOME="$maison/data" XDG_STATE_HOME="$maison/state" \
    XDG_CONFIG_HOME="$maison/config" XDG_CACHE_HOME="$maison/cache" LD_LIBRARY_PATH="$bibs" \
    XDG_RUNTIME_DIR="$prise_reelle" WAYLAND_DISPLAY="$(prise)" \
    timeout "$delai" "${coupe[@]}" "${GLUCOSE_EXE:-$(cat "$etat/programme" 2>/dev/null)}" "$@"; code=$?
  if [ $code -eq 124 ]; then
    echo "porte : aucune réponse en ${delai} s — Glucose attend peut-être une réponse à une question (capture : piloter.sh capture <f.png>), ou la prise ($prise_reelle) est morte" >&2
  fi
  exit $code ;;
# Recadrée sur ce qu'on juge (« x,y LxH », en pixels de la capture), ou « moitie » pour la mise en
# page entière : la règle (MÉTHODE § 5), une image pleine pèse ~1 600 jetons relus.
capture) case "${3:-}" in
  "") wl grim "$2" ;; moitie) wl grim -s 0.5 "$2" ;; *) wl grim -g "$3" "$2" ;;
  esac ;;
# `filmer <f.mkv> <secondes>` : l'écran du pilote filmé (wf-recorder), en fond — chaque image que le
# compositeur reçoit, là où `capture` n'en prend qu'une par appel (🐞 83, un tremblement d'une image).
# `ffmpeg -i f.mkv -vf crop=… img%03d.png` les sépare ensuite.
filmer) (wl timeout -s INT "$3" "$(outil wf-recorder)/bin/wf-recorder" -y -c ffv1 -f "$2" > "$2.txt" 2>&1 &) ;;
presse-lire) wl timeout 5 "$(outil wl-clipboard)/bin/wl-paste" --no-newline ;;
presse-ecrire) printf '%s' "$2" | wl "$(outil wl-clipboard)/bin/wl-copy" ;;
presse-image) wl "$(outil wl-clipboard)/bin/wl-copy" --type image/png < "$2" ;;
presse-fichiers) shift; printf 'file://%s\r\n' "$@" | wl "$(outil wl-clipboard)/bin/wl-copy" --type text/uri-list ;;
arreter)
  c=$(compo)
  ordre 'fin\n' 2>/dev/null
  kill "$(cat "$etat/pointeur.pid")" 2>/dev/null
  [ -e "$etat/niri.pid" ] && kill "$(cat "$etat/niri.pid")" 2>/dev/null
  kill "$(cat "$etat/sway.pid")" 2>/dev/null
  rm -f "$etat/niri.pid" "$etat/prise"
  tuer_vivants "$c" || exit 1
  rm -rf "$c" ;;
*) echo "usage : voir l'en-tête"; exit 2 ;;
esac
