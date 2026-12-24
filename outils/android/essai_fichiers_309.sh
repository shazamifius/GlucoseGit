#!/usr/bin/env bash
# **Des fichiers vers Glucose, au téléphone virtuel** (🐞 309) : treize `.md` et `.patch` choisis dans Fichiers et partagés d'un coup, Glucose
# fermé puis ouvert ; les mêmes, pris par « Ajouter des fichiers… » ; une archive, qui se nomme ; une photo, une vidéo, un lien ; et trois adresses piégées, qui ne s'ouvrent pas.
# Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Les captures se regardent.
#
#   GLUCOSE_TELEPHONE=… [GLUCOSE_ANDROID=…] bash outils/android/essai_fichiers_309.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,6p' "$0"; exit 2; }
D=$1; mkdir -p "$D/lot"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app; L=/sdcard/Download/lot309; faux=0
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
journal() { T adb logcat -d -s Glucose 2> /dev/null | tr -d '\r'; }
attendre() { for _ in $(seq 20); do journal | grep -q "$1" && { echo oui; return; }; sleep 0.5; done; echo non; }
# Le centre de ce qui porte ce texte ou cette description, sur l'écran du système ; rien s'il n'y est pas.
ou() { sh_ 'uiautomator dump /sdcard/vue.xml > /dev/null; cat /sdcard/vue.xml' | python3 -I -c '
import re, sys
for n in re.findall(r"<node [^>]*>", sys.stdin.read()):
    dit = re.findall(r"(?:text|content-desc)=\"([^\"]*)\"", n)
    if any(re.fullmatch(sys.argv[1], d) for d in dit):
        a, b, c, d = map(int, re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", n).groups())
        print((a + c) // 2, (b + d) // 2); break' "$1"; }
toucher() { local p; for _ in $(seq 8); do p=$(ou "$1"); [ -n "$p" ] && { sh_ input tap $p; sleep 0.7; return 0; }; sleep 0.4; done; echo "introuvable à l'écran : $1" >&2; T capture "$D/introuvable.png"; return 1; }
presser() { local p; for _ in $(seq 8); do p=$(ou "$1"); [ -n "$p" ] && { sh_ input swipe $p $p 900; sleep 0.7; return 0; }; sleep 0.4; done; echo "introuvable à l'écran : $1" >&2; return 1; }
tout_choisir() { presser '01 Défauts non corrigés\.md' && toucher 'More options|Plus d.options' && toucher 'Select all|Tout sélectionner'; }
partager_le_lot() {
  # Rouverte, Fichiers garde ce qui y était choisi : elle repart à zéro.
  sh_ "am force-stop com.google.android.documentsui; am force-stop com.android.documentsui"
  sh_ "am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot309" > /dev/null; sleep 1.5
  tout_choisir && toucher 'Share|Partager' && sleep 1.5
  T capture "$D/$1-feuille.png"
  for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.8; done
  toucher Glucose
}
recu() { local r; r=$(attendre "partage : .* $1 fichier(s) copie(s), $2 illisible"); [ "$r" = oui ] || journal | grep 'partage :' >&2; echo "$r"; }

python3 -I - "$D/lot" <<'P'
import pathlib, sys
d = pathlib.Path(sys.argv[1])
for i in range(1, 14):
    if i == 1: nom, texte = "01 Défauts non corrigés.md", "# Défauts\n\n- le premier\n- le second\n"
    elif i % 2: nom, texte = f"{i:02} note.md", f"# Note {i}\n\n" + "Une ligne de plus.\n" * i
    else: nom, texte = f"{i:02}-correctif.patch", f"--- a/{i}.rs\n+++ b/{i}.rs\n@@ -1 +1 @@\n" + "-avant\n+après\n" * i
    (d / nom).write_text(texte)
P
T adb root > /dev/null; sleep 2; T adb wait-for-device
# Un fichier effacé reste au catalogue du téléphone : « Tout sélectionner » le prendrait, et Glucose le dirait illisible, avec raison.
sh_ "rm -rf $L; content delete --uri content://media/external/file --where \"_data LIKE '%/lot309/%'\"; mkdir -p $L"
T adb push "$D/lot/." "$L/" > /dev/null
juge "$([ "$(sh_ "ls $L | wc -l")" = 13 ] && echo oui)" "treize fichiers sur le téléphone"
sh_ pm clear $A > /dev/null; T adb logcat -c

partager_le_lot 1-ferme
juge "$(recu 13 0)" "Glucose fermé : les treize arrivent"; sleep 3; sh_ input tap 540 1665; sleep 1.5; T capture "$D/1-ferme.png"
sh_ input keyevent HOME; T adb logcat -c; sleep 1
partager_le_lot 2-ouvert
juge "$(recu 13 0)" "Glucose ouvert : les treize arrivent"; sleep 2; T capture "$D/2-ouvert.png"

# Le bouton : sur une feuille neuve, le menu du vide (deux touchers), « Ajouter des fichiers… » à sa place en 1080 x 2400.
sh_ pm clear $A > /dev/null; T adb logcat -c; sh_ am start -n $A/.MainActivity > /dev/null; attendre 'fenetre :' > /dev/null; sleep 3
sh_ input tap 540 1665; sleep 1; sh_ "input tap 540 1900; input tap 540 1900"; sleep 1.5; T capture "$D/3-menu.png"
sh_ input tap 260 730; sleep 2.5; T capture "$D/3-selecteur.png"
# Toujours par le dossier : « Récents », où il s'ouvre, garde aussi des fichiers d'avant.
toucher 'Show roots|Afficher les.*' && toucher 'Downloads|Téléchargements' && toucher lot309
tout_choisir && toucher 'Open|OPEN|Select|SELECT|Ouvrir|OUVRIR|Sélectionner|SÉLECTIONNER'
juge "$(recu 13 0)" "le bouton : les treize arrivent"; sleep 2; T capture "$D/3-bouton.png"

# Une photo et une archive, chacune par « Partager » : les photos en mémoire, l'archive refusée à son nom.
un_seul() { sh_ "rm -rf $L/*"; T adb push "$1" "$L/" > /dev/null; sh_ input keyevent HOME; T adb logcat -c; sh_ "am force-stop com.google.android.documentsui; am force-stop com.android.documentsui"
  sh_ "am start -a android.intent.action.VIEW -t vnd.android.document/directory -d content://com.android.externalstorage.documents/document/primary%3ADownload%2Flot309" > /dev/null; sleep 1.5
  presser "$(basename "$1")" && toucher 'Share|Partager' && sleep 1.5
  for _ in 1 2 3; do [ -n "$(ou Glucose)" ] && break; sh_ input swipe 540 1900 540 700 300; sleep 0.8; done; toucher Glucose; }
python3 -I - "$D" <<'P'
import pathlib, struct, sys, zipfile, zlib
d = pathlib.Path(sys.argv[1])
with zipfile.ZipFile(d / "archive.zip", "w") as z: z.writestr("a.txt", "a")
bloc = lambda t, o: struct.pack(">I", len(o)) + t + o + struct.pack(">I", zlib.crc32(t + o))
ligne = lambda y: b"\0" + b"".join(bytes((x % 256, y * 2 % 256, 90)) for x in range(160))
(d / "photo.png").write_bytes(b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", struct.pack(">IIBBBBB", 160, 120, 8, 2, 0, 0, 0))
    + bloc(b"IDAT", zlib.compress(b"".join(ligne(y) for y in range(120)))) + bloc(b"IEND", b""))
P
un_seul "$D/photo.png"; juge "$(attendre 'partage : 1 image(s) lue(s), 0 fichier')" "une photo arrive comme avant"
un_seul "$D/archive.zip"; juge "$(recu 1 0)" "une archive se reçoit"; sleep 1.5; T capture "$D/4-archive.png"
juge "$([ "$(sh_ "ls /data/data/$A/files/glucose/telechargements | grep -c zip")" = 0 ] && echo oui)" "et n'y laisse aucune copie"

# Un lien par une autre application, puis une vidéo par Fichiers, qui pose sa question : comme avant.
sh_ input keyevent HOME; T adb logcat -c; sleep 1
sh_ "am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT 'https://fr.wikipedia.org/wiki/Eau' -n $A/.MainActivity" > /dev/null
sleep 5; T capture "$D/4-lien.png"
cp "$ICI/../../crates/glucose-desktop/tests/donnees/rouge-64x48.mp4" "$D/video.mp4"
un_seul "$D/video.mp4"; juge "$(recu 1 0)" "une vidéo arrive comme avant"; sleep 2; T capture "$D/4-video.png"

# Les adresses piégées : le dossier privé de Glucose, par un chemin et par son propre fournisseur.
envoyer() { sh_ "am start -a android.intent.action.SEND -t '*/*' --grant-read-uri-permission --eu android.intent.extra.STREAM '$1' -n $A/.MainActivity" > /dev/null; }
sh_ "echo secret > /data/data/$A/files/glucose/partages-309.txt; mkdir -p /data/data/$A/files/glucose/partages; echo secret > /data/data/$A/files/glucose/partages/309.txt; chmod -R a+rX /data/data/$A/files/glucose/partages"
for piege in "file:///data/data/$A/files/glucose/partages-309.txt" "content://$A.fichiers/partages/309.txt" "content://0@$A.fichiers/partages/309.txt"; do
  T adb logcat -c; envoyer "$piege"
  juge "$(recu 0 1)" "refusée : $piege"
done
sleep 1; T capture "$D/5-pieges.png"
sh_ "rm -f /data/data/$A/files/glucose/partages-309.txt /data/data/$A/files/glucose/partages/309.txt; rm -rf $L"
journal | grep -i panic && faux=1
exit $faux
