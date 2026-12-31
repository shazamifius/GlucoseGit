#!/usr/bin/env bash
# **Tué entre un nœud et sa photo** (🐞 562, fiche 721), avec de vrais Glucose hors écran. Cinq photos de 54 Mo collées, puis :
#   1. tué net au milieu de la première, rouvert : les cinq nœuds y sont, et les cinq photos reviennent de leurs fichiers ;
#   2. leurs fichiers partis avant de rouvrir : les cinq nœuds y sont encore, et chaque photo qui manque le dit (capture) ;
#   3. arrêté au milieu d'une photo : la copie de ce fichier, ouverte ailleurs, a les cinq nœuds ; une seconde fenêtre qui le
#      demande se le voit refuser, le dit (capture), et n'y touche pas ; le premier reprend, et tout y est ;
#   4. ce document tué, ouvert par une version d'avant (GLUCOSE_AVANT), puis de nouveau par celle-ci.
#
# Les scènes 2 et 4, et la 3, se jouent côte à côte : une minute environ.
#
#   GLUCOSE_EXE=… [GLUCOSE_AVANT=…] bash outils/pilote/essai_photos_562.sh <dossier neuf>
set -u
D=$(realpath -m "$1"); EXE=$(realpath "${GLUCOSE_EXE:?}"); P=$(cd "$(dirname "$0")" && pwd)/piloter.sh
[ -e "$D" ] && { echo "$D existe déjà : un dossier neuf" >&2; exit 2; }
mkdir -p "$D/photos"
python3 -I - "$D/photos" <<'P'
import os, struct, sys, zlib
morceau = lambda n, c: struct.pack(">I", len(c)) + n + c + struct.pack(">I", zlib.crc32(n + c))
for i in range(1, 6):
    brut = b"".join(b"\0" + os.urandom(18000) for _ in range(3000))
    with open(f"{sys.argv[1]}/photo-{i:02}.png", "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + morceau(b"IHDR", struct.pack(">IIBBBBB", 3000, 3000, 16, 2, 0, 0, 0)) + morceau(b"IDAT", zlib.compress(brut, 0)) + morceau(b"IEND", b""))
P
p() { local qui=$1; shift; PILOTE_ETAT="$D/etat-$qui" bash "$P" "$@"; }
trap 'for q in "$D"/etat-*; do PILOTE_ETAT="$q" bash "$P" arreter; done > /dev/null 2>&1' EXIT
dit() { if [ "$1" = "$2" ]; then echo "OUI  $3 : $1"; else echo "NON  $3 : $1, attendu $2"; touch "$D/faux"; fi; }
# lance <pilote> <programme> <maison> : attend sa porte.
lance() {
  rm -rf "$3/state/glucose/attention"
  p "$1" demarrer "$3" "$D/sortie-$1-$(basename "$3")" GLUCOSE_EXE="$2" DBUS_SESSION_BUS_ADDRESS=unix:path=/nulle-part > /dev/null 2>&1
  for _ in $(seq 100); do [ -n "$(ls "$3/state/glucose/attention" 2> /dev/null)" ] && break; sleep 0.2; done; sleep 2
}
arrete() { p "$1" arreter > /dev/null 2>&1; }
pid() { # le Glucose de ce pilote, pas ses enveloppes
  local d; for d in /proc/[0-9]*; do
    [ "$(readlink "$d/exe" 2> /dev/null)" = "$(cat "$D/etat-$1/programme")" ] && tr '\0' '\n' < "$d/environ" 2> /dev/null | grep -qx "XDG_RUNTIME_DIR=$(cat "$D/etat-$1/compo")" && basename "$d"; done | head -1; }
photos() { p "$1" porte lire 2> /dev/null | grep -o '"sorte":"photo"' | wc -l; }
ouvre() { mkdir -p "$1/state/glucose/brouillons"; printf '%s' "$2" > "$1/state/glucose/brouillons/dernier-document.txt"; }
doc() { ls "$1"/state/glucose/brouillons/*.glucose 2> /dev/null | head -1; }
pese() { stat -c %s "$1" 2> /dev/null || echo 0; }
entrees() { echo $(($(pese "$1") / 54000000)); }
# attend_les_photos <document> : qu'elles y soient toutes, vingt secondes au plus.
attend_les_photos() { for _ in $(seq 100); do [ "$(entrees "$1")" -ge 5 ] && break; sleep 0.2; done; sleep 1; }
montre() { p "$1" alt f; sleep 1.5; p "$1" capture "$D/$2.png" moitie; }
# colle_et <pilote> <document> <signal> <octets> <dossier> : colle les cinq photos, et frappe Glucose dès que son document a grossi de tant.
colle_et() {
  local n avant fin; n=$(pid "$1"); avant=$(pese "$2"); fin=$((SECONDS + 20))
  p "$1" presse-fichiers "$5"/photo-0?.png; p "$1" aller 960 560; sleep 0.4; p "$1" ctrl v &
  while [ $(($(pese "$2") - avant)) -le "$4" ] && [ $SECONDS -lt $fin ]; do :; done
  kill "-$3" "$n"; echo "     $3 quand le document avait $(($(pese "$2") - avant)) octets de plus"; wait $!
}

lance a "$EXE" "$D/base"; p a presse-ecrire "Une note, avant les photos."; p a aller 400 300; sleep 0.3; p a ctrl v; sleep 1.5; arrete a
[ -f "$(doc "$D/base")" ] || { echo "NON  pas de document de départ"; exit 1; }
for m in un trois; do cp -r "$D/base" "$D/$m"; ouvre "$D/$m" "$(doc "$D/$m")"; done

ailleurs() { # la scène 3
  local d somme; d=$(doc "$D/trois"); lance c "$EXE" "$D/trois"; colle_et c "$d" STOP 70000000 "$D/photos-3"
  somme=$(sha256sum < "$d")
  # Tel que ce fichier est à cet instant, sa photo coupée : ce qu'en porterait un dossier synchronisé.
  cp "$d" "$D/copie.glucose"; ouvre "$D/ailleurs" "$D/copie.glucose"
  # Et lui-même, demandé par son nom comme d'un double-clic : tenu par un autre, il se refuse et le dit (capture).
  printf '#!/usr/bin/env bash\n[ $# = 0 ] && exec "%s" "%s"\nexec "%s" "$@"\n' "$EXE" "$d" "$EXE" > "$D/par-son-nom"; chmod +x "$D/par-son-nom"
  { lance e "$D/par-son-nom" "$D/refuse"; p e capture "$D/3-refuse.png" moitie; arrete e; } & local e=$!
  lance b "$EXE" "$D/ailleurs"; dit "$(photos b)" 5 "3. sa copie prise au milieu d'une photo, des nœuds"; montre b 3-copie; arrete b; wait $e
  dit "$(grep -ho '"rouvert":"[a-z]*"' "$D"/refuse/state/glucose/journal-technique/2*.txt)" '"rouvert":"echec"' "3. ouvert deux fois, la seconde fenêtre"
  dit "$([ "$somme" = "$(sha256sum < "$d")" ] && echo intact || echo change)" intact "3. le document, après elle"
  kill -CONT "$(pid c)"; attend_les_photos "$d"; dit "$(photos c)" 5 "3. le premier reprend, des nœuds"; arrete c
  dit "$(entrees "$d")" 5 "3. et des photos au document"
}
parties() { # la scène 2
  lance a "$EXE" "$D/deux"; dit "$(photos a)" 5 "2. leurs fichiers partis, des nœuds"; montre a 2-parties; arrete a
}
avant() { # la scène 4
  lance d "$(realpath "$GLUCOSE_AVANT")" "$D/quatre"; dit "$(photos d)" 5 "4. une version d'avant l'ouvre, des nœuds"; montre d 4-avant; arrete d
  lance d "$EXE" "$D/quatre"; dit "$(photos d)" 5 "4. puis celle-ci, des nœuds"; montre d 5-de-nouveau; arrete d
}

cp -r "$D/photos" "$D/photos-3"
ailleurs > "$D/3.txt" 2>&1 &
lance a "$EXE" "$D/un"; colle_et a "$(doc "$D/un")" KILL 1000000 "$D/photos"; arrete a
for m in deux quatre; do cp -r "$D/un" "$D/$m"; ouvre "$D/$m" "$(doc "$D/$m")"; done; ls -l "$D/un/state/glucose/brouillons" > "$D/apres-la-mort.txt"
lance a "$EXE" "$D/un"; attend_les_photos "$(doc "$D/un")"
dit "$(photos a)" 5 "1. tué puis rouvert, des nœuds"; montre a 1-rouvert; arrete a; dit "$(entrees "$(doc "$D/un")")" 5 "1. et des photos au document"
mv "$D/photos" "$D/photos-parties"
[ -n "${GLUCOSE_AVANT:-}" ] && { avant > "$D/4.txt" 2>&1 & }
parties; wait; cat "$D/3.txt" "$D/4.txt" 2> /dev/null
grep -rh -i 'panicked' "$D"/sortie-*/sortie.txt && touch "$D/faux"
[ ! -e "$D/faux" ]
