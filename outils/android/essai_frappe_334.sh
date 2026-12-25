#!/usr/bin/env bash
# **Mille lettres tapées pendant que Glucose change le texte**, au téléphone virtuel (🐞 334) : un clavier qui compose
# (`clavier_essai/`) tape des mots ; pendant ce temps, `Ctrl+V` pose « # » trois fois par seconde. On compte ce qui manque ou se répète.
# Glucose est déjà installé. **Efface les données de Glucose sur ce téléphone.** Environ une minute.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_frappe_334.sh <dossier> [ms entre deux lettres] [lettres] [lettres déjà là]
set -u
[ $# -ge 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$(realpath -m "$1"); MS=${2:-40}; N=${3:-1000}; LONG=${4:-0}; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
SDK=${ANDROID_HOME:-$HOME/.cache/glucose-android/sdk/libexec/android-sdk}; BT=$(ls -d "$SDK"/build-tools/* | tail -1)
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2> /dev/null | tr -d '\r'; }
if [ ! -f "$D/clavier.apk" ]; then
  J=$(dirname "$(ls -d /nix/store/*openjdk-[12]*/bin/javac /nix/store/*jdk*/bin/javac 2> /dev/null | head -1)"); export PATH=$J:$PATH
  P=$(ls -d "$SDK"/platforms/* | tail -1)/android.jar; W=$(mktemp -d)
  "$BT/aapt2" compile --dir "$ICI/clavier_essai/res" -o "$W/r.zip" \
    && "$BT/aapt2" link -o "$W/a.apk" -I "$P" --manifest "$ICI/clavier_essai/AndroidManifest.xml" "$W/r.zip" \
    && javac -nowarn --release 11 -cp "$P" -d "$W" "$ICI/clavier_essai/Compose.java" \
    && "$BT/d8" --min-api 28 --lib "$P" --output "$W" "$W"/essai/clavier/*.class && (cd "$W" && python3 -I -m zipfile -l a.apk > /dev/null \
    && python3 -I -c 'import zipfile; zipfile.ZipFile("a.apk", "a").write("classes.dex")') \
    && keytool -genkeypair -keystore "$W/k.jks" -storepass essais -alias k -keyalg RSA -dname CN=essai > /dev/null 2>&1 \
    && "$BT/zipalign" 4 "$W/a.apk" "$W/b.apk" && "$BT/apksigner" sign --ks "$W/k.jks" --ks-pass pass:essais "$W/b.apk" \
    && mv "$W/b.apk" "$D/clavier.apk" || { echo "le clavier d'essai ne se construit pas"; exit 1; }
  rm -rf "$W"
fi
avant=$(sh_ settings get secure default_input_method)
T adb uninstall essai.clavier > /dev/null 2>&1; T adb install "$D/clavier.apk" > /dev/null  # chaque construction a sa clé
for _ in 1 2 3 4 5; do  # Android ne connaît pas aussitôt un clavier qui vient d'arriver
  sh_ 'ime enable essai.clavier/.Compose; ime set essai.clavier/.Compose' > /dev/null
  [ "$(sh_ settings get secure default_input_method)" = essai.clavier/.Compose ] && break; sleep 1
done
rendre() { sh_ "ime set $avant" > /dev/null; }; trap rendre EXIT
sh_ pm clear $A > /dev/null; T adb logcat -G 16M; T adb logcat -c
sh_ "monkey -p $A -c android.intent.category.LAUNCHER 1" > /dev/null; sleep 4; sh_ input tap 540 1665; sleep 1
sh_ 'input tap 540 1500; input tap 540 1500'; sleep 1; sh_ input tap 130 208; sleep 2  # le vide deux fois, « Écrire ici »
sh_ 'am broadcast -a essai.TAPE --es t "#" --ei ms 1; sleep 0.5; input keycombination 113 29; sleep 0.3; input keycombination 113 52' > /dev/null; sleep 1
T adb logcat -d -s ESSAI | grep -q fini || { echo "le clavier d'essai ne répond pas"; T capture "$D/muet.png"; exit 1; }
finis=1
if [ "$LONG" -gt 0 ]; then  # un long texte d'abord : le clavier n'en tient que les alentours du curseur
  sh_ "am broadcast -a essai.TAPE --es t $(python3 -I -c 'import sys; print(("mmmmm_" * (int(sys.argv[1]) // 6 + 1)) + "|")' "$LONG" | sed 's/|/\\|/') --ei ms 3" > /dev/null
  finis=2; for _ in $(seq 60); do [ "$(T adb logcat -d -s ESSAI | grep -c fini)" -ge 2 ] && break; sleep 1; done; sleep 1
fi
tape=$(python3 -I -c 'import sys; n = int(sys.argv[1]); m = "abcdefghij_klmno_pqrstuvw_xyz_"; print((m * (n // len(m) + 1))[:n])' "$N")
sh_ "am broadcast -a essai.TAPE --es t $tape --ei ms $MS" > /dev/null
collages=0; fin=$((SECONDS + N * MS / 1000 + 20))
until T adb logcat -d -s ESSAI | tr -d '\r' | grep -c fini | grep -qx $((finis + 1)); do
  sh_ 'for i in 1 2 3 4 5 6 7 8; do input keycombination 113 50; sleep 0.3; done'; collages=$((collages + 8)); [ $SECONDS -lt $fin ] || break
done
sleep 2; sh_ 'am broadcast -a essai.DIS' > /dev/null; sleep 1; T capture "$D/fin.png"
T adb logcat -d -s ESSAI | tr -d '\r' > "$D/journal.txt"
# Plus de deux mille lettres par seconde débordent la file d'Android entre deux applications : il en jette avant Glucose.
jetees=$(T adb logcat -d | grep -c 'Binder transaction failure.*No space left')
[ "$jetees" = 0 ] || { echo "NON  Android a jeté $jetees envois du clavier d'essai : ce passage ne prouve rien"; exit 1; }
python3 -I - "$D/journal.txt" "$tape" "$collages" <<'P'
import re, sys
journal, tape = open(sys.argv[1], errors="replace").read(), sys.argv[2].replace("_", " ")
vus = re.findall(r"tient \[(.*?)\]", journal, re.S)
if not vus: sys.exit("NON  le champ n'a rien dit")
texte, poses = vus[-1].replace("#", ""), vus[-1].count("#")
# La plus longue suite commune : le texte tapé se répète, un simple alignement s'y perd.
ligne = [0] * (len(texte) + 1)
for a in tape:
    coin = 0
    for k, b in enumerate(texte, 1): coin, ligne[k] = ligne[k], coin + 1 if a == b else max(ligne[k], ligne[k - 1])
devant = "".join(f" (et {n} dans ce qui était déjà là)" for n in re.findall(r"devant : ([1-9]\d*)", journal)[-1:])
abimes = int(re.findall(r"(\d+) mots abîmés", journal)[-1])
perdues, trop = len(tape) - ligne[-1], len(texte) - ligne[-1]
print(f"{len(tape)} lettres tapées, {poses} collages pris sur {sys.argv[3]}{devant} : {perdues} perdues, {trop} en trop, {abimes} mots abîmés dans ce qui était déjà là, {journal.count('relance true')} relances")
sys.exit(bool(perdues or trop or abimes))
P
