#!/usr/bin/env bash
# **Quand rien ne change, Glucose dort** : une garde qui compte le repos, pas les images. Un cœur entier avait tourné
# à vide sous chaque texte en saisie, de la bêta 14 à la 25, sans une image de trop : rien ne le voyait.
#
#   bash outils/pilote/essai_repos.sh <dossier neuf> [binaire] [état…]
#
# Chaque état qui dure a son Glucose, hors écran, tous ensemble. Une fois l'état posé et son image prise, dix secondes :
# le processeur que prennent tous ses fils (ms par seconde), et combien de fois le fil principal s'éveille (par seconde ;
# un fil qui ne dort plus n'en a aucun). Les deux ont un plafond, tiré de ce que l'état a à faire.
set -u
D=$(realpath -m "$1"); exe=${2:-$(cd "$(dirname "$0")/../.." && pwd)/target/essai/glucose-desktop}
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
ici=$(cd "$(dirname "$0")" && pwd); P=$ici/piloter.sh; mkdir -p "$D"
shift; [ $# -gt 0 ] && shift
[ $# -gt 0 ] || set -- rien glisse saisie palette question message minuteur gif ${PARTAGE_PAR:+partage}
SECONDES=${SECONDES_DE_REPOS:-10}

# L'état : ses gestes, puis ce qu'il a à faire par seconde — un curseur clignote deux fois, le minuteur avance d'une
# seconde, un GIF change de toile. Une échéance vaut au plus cinq éveils et quatre millisecondes ; hors d'elles, cinq millisecondes, la mesure en ayant une de grain.
# **Une échéance qui ne bat pas fait tomber l'essai** : le bouton du minuteur avait bougé, et l'essai mesurait un repos vide.
palette() { G ctrlmaj p; sleep 1.2; }
poser() {
  case $1 in
    rien) echeances=0 ;;
    # La vue lâchée sur un demi-pixel tout juste : elle sautait d'un pixel à chaque image, sans fin (🐞 424).
    glisse) G touche t; sleep 0.5; G clic 1300 700; sleep 0.8; G taper un; G touche Escape; sleep 0.5; G clic 700 800; sleep 0.5
            G aller-juste 700 800; sleep 0.3; G milieu-presser; sleep 0.3; G aller-juste 720 800; sleep 0.3
            G aller-juste 740.5 830.5; sleep 0.3; G milieu-relacher; echeances=0 ;;
    saisie) G touche t; sleep 1; G clic 1300 700; sleep 1; G taper court; echeances=2 ;;
    # Le curseur de la palette et des questions ne clignote pas.
    palette) palette; echeances=0 ;;
    question) palette; G taper "enregistrer sous"; sleep 0.8; G touche Return; echeances=0 ;;
    # Écrire dans le passé se refuse, et le refus reste affiché jusqu'au geste suivant.
    message) G touche t; sleep 0.5; G clic 900 600; sleep 0.8; G taper un; G touche Escape; sleep 0.5; G ctrl h; sleep 1
             G clic 20 152; sleep 1; G touche t; sleep 0.5; G clic 900 800; echeances=0 ;;
    minuteur) G clic 617 24; sleep 1; G clic 57 213; echeances=1 ;;
    gif) G presse-fichiers "$ici/../../fuzz/graines/image/anime.gif"; G ctrl v; echeances=10 ;;
    # Demande un relais : `PARTAGE_PAR=http://127.0.0.1:8787`, celui de `npx wrangler dev` dans `outils/porte`.
    partage) palette; G taper collaborer; sleep 0.8; G touche Return; sleep 1.5; G touche Return; sleep 2; G touche Return
             sleep 3; G touche Escape; echeances=0 ;;
    *) echo "état inconnu : $1" >&2; exit 2 ;;
  esac
}
processeur() { awk '{sub(/^.*\) /, ""); print ($12 + $13) * 10}' "/proc/$1/stat"; }
eveils() { awk '/^voluntary/ {print $2}' "/proc/$1/task/$1/status"; }

jouer() {
  local etat=$1 pid a b c d; export PILOTE_ETAT=$D/$etat/etat
  G() { bash "$P" "$@" > /dev/null 2>&1 < /dev/null; }
  mkdir -p "$D/$etat"; trap 'G arreter' EXIT
  G demarrer "$D/$etat/maison" "$D/$etat/sortie" GLUCOSE_EXE="$exe" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part \
    ${PARTAGE_PAR:+GLUCOSE_RELAIS="$PARTAGE_PAR"} GLUCOSE_SCENARIO=/aucun  # celui du pilote réveille la boucle toutes les 20 ms
  for _ in $(seq 100); do [ -s "$D/$etat/sortie/binaire.sha256" ] && break; sleep 0.2; done; sleep 4
  pid=$(for p in $(pgrep -f -- "^$exe"); do
    tr '\0' '\n' < "/proc/$p/environ" 2>/dev/null | grep -qxF "HOME=$D/$etat/maison" && echo "$p"; done | head -1)
  [ -n "$pid" ] || { echo "$etat : Glucose n'est pas parti"; exit 1; }
  poser "$etat"; sleep "${ATTENTE:-3}"
  a=$(processeur "$pid"); b=$(eveils "$pid"); sleep "$SECONDES"; c=$(processeur "$pid"); d=$(eveils "$pid")
  G capture "$D/$etat.png" moitie
  awk -v e="$etat" -v ms=$((c - a)) -v n=$((d - b)) -v s="$SECONDES" -v k="$echeances" 'BEGIN {
    ms /= s; n /= s; parti = (n >= k / 2); bon = (parti && ms <= 5 + 4 * k && n <= 1 + 5 * k)
    printf "%-9s %7.1f ms/s (au plus %d)   %5.1f éveils/s (au plus %d)   %s\n", e, ms, 5 + 4 * k, n, 1 + 5 * k, bon ? "ok" : parti ? "TOMBE" : "TOMBE : rien ne bat"
    exit !bon }'
}
fils=(); mauvais=0
for etat in "$@"; do (jouer "$etat") & fils+=($!); done
for f in "${fils[@]}"; do wait "$f" || mauvais=1; done
echo "images : $D"; exit $mauvais
