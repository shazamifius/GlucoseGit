#!/usr/bin/env bash
# **Le document, quand l'écrire se passe mal** (🐞 286, 289, 298) : un vrai Glucose, un vrai petit disque (3 Mo de `tmpfs`, sans
# `sudo`), et la comparaison nœud par nœud de ce qu'on voyait avec ce qui se rouvre.
#   `sous`    : le disque plein, « Enregistrer sous » ailleurs, tué net : la copie rouverte a tout.
#   `quitter` : le disque plein, on ferme, « Réessayer » : la question revient ; la place faite, il se ferme, et tout y est.
#   `tuer`    : tué net pendant qu'on écrit, trois fois de suite : chaque texte rouvert est entier, et ce qui précède la mort y est.
#
#   GLUCOSE_EXE=<binaire> bash outils/pilote/essai_ecrire_286.sh <dossier> sous|quitter|tuer
#
# Regarder `question.png` et `revient.png` (mode `quitter`).
set -u
if [ "${DEDANS:-}" != oui ]; then DEDANS=oui exec unshare -rm bash "$0" "$@"; fi
D=$(realpath -m "$1"); MODE=$2; ICI=$(cd "$(dirname "$0")" && pwd);
export GLUCOSE_EXE
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/petit" "$D/grand"; mount -t tmpfs -o size=3m petit "$D/petit" || exit 1
ETAT=/tmp/glucose-pilote-ecrire-$MODE
A() { PILOTE_ETAT=$ETAT bash "$ICI/piloter.sh" "$@"; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
attendre() { for _ in $(seq 40); do "$@" && { echo oui; return; }; sleep 0.25; done; echo non; }
vit() { local c; c=$(cat "$ETAT/compo") && [ -S "$c/glucose-agents.sock" ] && A porte lire >/dev/null 2>&1; }
demarrer() { A demarrer "$D/a" "$D/$1" GLUCOSE_PERF=1 DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; attendre vit >/dev/null; }
glucose() { local p; for p in $(pgrep -f glucose-desktop) $(pgrep -f -- "^$GLUCOSE_EXE( |\$)"); do
  cat "/proc/$p/environ" 2>/dev/null | tr "\0" "\n" | grep -qx "HOME=$D/a" && echo "$p"; done | sort -u; }
ferme() { [ -z "$(glucose)" ]; }
tuer() { kill -KILL $(glucose); sleep 0.5; A arreter; }
ecrit() { grep -aqs "$1" "$2"; }
long() { printf '%s ' "$1"; head -c "${2:-9000}" /dev/urandom | base64 -w 0; }
voir() { A porte lire niveau=complet > "$D/$1.json" 2>/dev/null; }
# Chaque nœud, tous ses champs — sauf la parenté, que l'IA de Glucose recalcule à chaque ouverture : ce qui manque, ce qui est en trop, ce qui diffère.
pareils() { python3 -I - "$D/$1.json" "$D/$2.json" <<'P'
import json,sys
a,b=({n['id']:{k:v for k,v in n.items() if k!='parente'} for n in json.load(open(f))['noeuds']} for f in sys.argv[1:])
manque,trop=sorted(a.keys()-b.keys()),sorted(b.keys()-a.keys())
autres=[(i,[k for k in a[i].keys()|b[i].keys() if a[i].get(k)!=b[i].get(k)]) for i in a.keys()&b.keys() if a[i]!=b[i]]
print(f"     {len(a)} nœuds avant, {len(b)} après ; manquent {manque}, en trop {trop}, différents {autres}")
sys.exit(bool(manque or trop or autres or len(a)<6))
P
}
compare() { voir "$2"; pareils "$1" "$2" && juge oui "$3" || juge non "$3"; }
trap 'A arreter 2>/dev/null' EXIT

# L'accord des agents se retient par document : il en naît d'abord un.
A demarrer "$D/a" "$D/a0" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part >/dev/null; sleep 4
A touche t; sleep 0.4; A clic 1790 250; sleep 0.8; A taper ne; A touche Escape; sleep 0.4; A touche Escape; sleep 2; A arreter
demarrer a1; sleep 1
[ "$MODE" = tuer ] && DOC=$D/grand/doc.glucose || DOC=$D/petit/doc.glucose
nommer() { A presse-ecrire "$2"; sleep 0.3; $1; sleep 1.5; A ctrl a; A ctrl v; sleep 0.5; A touche Return; }
nommer "A ctrl s" "$DOC"; 
# Sans lui, rien de ce qui suit ne parlerait du petit disque.
[ "$(attendre test -s "$DOC")" = oui ] || { A capture "$D/sans-fichier.png"; echo "RATÉ  le document n'a pas son fichier : l'essai ne dit rien"; exit 1; }
A porte poser-membrane id=m titre="Une membrane" x=0 y=900 largeur=900 hauteur=420 >/dev/null
A porte poser-texte id=s texte="Source" dans=m >/dev/null; A porte poser-texte id=c texte="Cible" dans=m >/dev/null
A porte relier id=f source=s cible=c >/dev/null; A porte poser-texte id=long texte="$(long avant 60000)" >/dev/null
juge "$(attendre ecrit Source "$DOC")" "il s'écrit"

if [ "$MODE" = tuer ]; then
  for tour in 1 2 3; do
    ( n=0; while n=$((n+1)); t="t$tour-$n $(head -c 3000 /dev/urandom | base64 -w 0)"; A porte poser-texte id="t$tour-$n" texte="$t" >/dev/null 2>&1; do
      printf '%s\n' "$t" >> "$D/dits.txt"; done ) &
    ecrivain=$!; sleep "2.$((RANDOM % 900 + 100))"; kill -KILL $(glucose); wait $ecrivain; A arreter; demarrer "a$tour-b"; sleep 0.5; voir "tour$tour"
    python3 -I - "$D/tour$tour.json" "$D/dits.txt" <<'P' && juge oui "tué en pleine écriture, tour $tour" || juge non "tué en pleine écriture, tour $tour"
import json,sys
la={n['id']:n.get('texte') for n in json.load(open(sys.argv[1]))['noeuds']}
dits=[l.rstrip('\n') for l in open(sys.argv[2])]
manque=[d.split()[0] for d in dits if d.split()[0] not in la]
faux=[d.split()[0] for d in dits if d.split()[0] in la and la[d.split()[0]]!=d]
base=[i for i in ('m','s','c','f','long') if i not in la]
print(f"     {len(dits)} textes dits posés ; manquent {manque}, abîmés {faux}, de la base {base}")
sys.exit(bool(manque or faux or base or not dits))
P
  done
  exit $faux
fi

head -c 10M /dev/zero > "$D/petit/bouchon" 2>/dev/null
for t in refusun refusdeux refustrois; do A porte poser-texte id=$t texte="$(long $t)" >/dev/null; sleep 0.3; done
sleep 1; ecrit refustrois "$DOC" && juge non "le disque est vraiment plein" || juge oui "le disque est vraiment plein"
voir avant
if [ "$MODE" = sous ]; then
  AILLEURS=$D/grand/ailleurs.glucose
  nommer "A ctrlmaj s" "$AILLEURS"; juge "$(attendre ecrit refustrois "$AILLEURS")" "« Enregistrer sous » a tout écrit ailleurs"
  A porte poser-texte id=ensuite texte="ensuite" >/dev/null; juge "$(attendre ecrit ensuite "$AILLEURS")" "et la suite s'y écrit"
  sleep 1; voir avant; A capture "$D/ailleurs.png"; tuer
  # La copie seule doit suffire.
  rm -f "$D"/a/state/glucose/brouillons/*.attente; umount "$D/petit"
  demarrer a2; sleep 1; compare avant apres "la copie rouverte est la même, nœud par nœud"
else
  sway=$(nix build --inputs-from "$ICI/../.." nixpkgs#sway --print-out-paths --no-link 2>/dev/null | head -1)
  croix() { local c; c=$(cat "$ETAT/compo"); XDG_RUNTIME_DIR=$c "$sway/bin/swaymsg" -s "$(ls "$c"/sway-ipc.* | head -1)" '[app_id=".*"] kill' >/dev/null; }
  croix; sleep 1.5; A capture "$D/question.png"; ferme && juge non "la croix pose sa question" || juge oui "la croix pose sa question"
  A touche Return; sleep 2; A capture "$D/revient.png"; ferme && juge non "encore refusé : la question revient" || juge oui "encore refusé : la question revient"
  rm "$D/petit/bouchon"; A touche Return; juge "$(attendre ferme)" "la place faite, « Réessayer » ferme"
  A arreter; demarrer a2; sleep 1; compare avant apres "rouvert, le même, nœud par nœud"
fi
exit $faux
