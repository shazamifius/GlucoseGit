#!/usr/bin/env bash
# **L'application pour Mac, telle qu'on la télécharge, ouverte et utilisée** : `essayer.sh <archive.zip> <dossier neuf>`.
# Aucune version ne se publie sans que ce fichier-là ait passé ici : signature entière, ouvert, un texte écrit, rouvert, un autre
# écrit à la suite, remplacé par lui-même ; et, venu d'internet, refusé avec les mots que la page de téléchargement annonce,
# jamais « endommagé ». Un non rend un code d'échec. À lancer sur une machine qu'on jette ensuite.
set -u
ZIP=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); D=$2; VU=$D/vu
mkdir -p "$VU"; R=${GITHUB_STEP_SUMMARY:-$VU/resume.md}; RATE=0
dire() { echo "$*" | tee -a "$R"; }
montrer() { dire '```'; "$@" 2>&1 | head -25 | tee -a "$R"; dire "code ${PIPESTATUS[0]}"; dire '```'; }
juger() { if [ "$1" = 0 ]; then dire "- **oui** : $2"; else dire "- **NON** : $2"; RATE=1; fi; }
capture() { screencapture -x -C "$VU/$1.png" && sips -Z 1400 "$VU/$1.png" > /dev/null; }
tourne() { pgrep -f "$1/Contents/MacOS/" > /dev/null; }
# Au plus tant de secondes : une question d'Apple à l'écran fait attendre `open` et `osascript` sans fin.
borne() { local s=$1; shift; perl -e 'alarm shift; exec @ARGV' "$s" "$@"; }
deballer() { rm -rf "$1"; mkdir -p "$(dirname "$1")"; ditto -x -k "$ZIP" "$(dirname "$1")"; }
d_internet() { xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$1"; }
ouvrir() { borne 15 open "$1" > "$VU/$2.txt" 2>&1 & local p=$!; sleep 12; capture "$2"; wait $p; }
mots_d_apple() { borne 10 osascript -e 'tell application "System Events" to get value of every static text of every window of process "CoreServicesUIAgent"' 2>&1; }
fermer() { pkill -f "$1/Contents/MacOS/"; killall CoreServicesUIAgent 2> /dev/null; sleep 3; }
ecrit() { find "$HOME" -name '*.glucose*' -newer "$D/avant" -not -path '*/work/*' -print0 2> /dev/null | xargs -0 grep -la "$1" 2> /dev/null | head -1; }

# La main : de vrais évènements du clavier et de la souris.
cat > "$D/main.swift" <<'S'
import CoreGraphics
import Foundation
let a = CommandLine.arguments
let source = CGEventSource(stateID: .hidSystemState)
func touche(_ code: CGKeyCode, _ lettre: String?) {
  for bas in [true, false] {
    let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: bas)!
    if let l = lettre { let u = Array(l.utf16); e.keyboardSetUnicodeString(stringLength: u.count, unicodeString: u) }
    e.post(tap: .cghidEventTap); usleep(40000)
  }
}
let codes: [Character: CGKeyCode] = ["a": 0, "s": 1, "d": 2, "c": 8, "e": 14, "r": 15, "t": 17, "o": 31, "u": 32, "n": 45, "m": 46]
switch a[1] {
case "taper": for c in a[2] { touche(codes[c]!, String(c)) }
case "echap": touche(53, nil)
default:
  let p = CGPoint(x: Double(a[2])!, y: Double(a[3])!)
  // La souris arrive par petits pas, comme une vraie : un saut seul ne dit pas toujours à la fenêtre où elle est.
  for k in 0...10 {
    let q = CGPoint(x: p.x - 50 + Double(k) * 5, y: p.y)
    CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: q, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(20000)
  }
  for t in [CGEventType.leftMouseDown, .leftMouseUp] {
    let e = CGEvent(mouseEventSource: source, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!
    e.setIntegerValueField(.mouseEventClickState, value: 1); e.post(tap: .cghidEventTap); usleep(150000)
  }
}
S
swiftc -o "$D/main" "$D/main.swift" 2>&1 | grep error
# Écrit ces mots à cet endroit. Le premier clic amène la question du journal technique, à chaque ouverture tant qu'on n'y a pas
# répondu : elle se referme sans réponse, et rien ne part. Sur un Mac lent, elle vient après le geste et prend les mots pour elle
# (lu sur la capture du 28/12) : ils ne sont alors dans aucun fichier, et on les écrit une seconde fois.
ecrire() {
  local essai; for essai in 1 2; do
    "$D/main" clic 700 600; sleep 2; "$D/main" echap; sleep 1
    "$D/main" taper t; sleep 1; "$D/main" clic "$2" "$3"; sleep 1
    "$D/main" taper "$1"; sleep 1; capture "$1"; "$D/main" echap; sleep 6
    [ -z "$(ecrit "$1")" ] || return
    dire "- « $1 » n'est dans aucun fichier après l'essai $essai"
  done
}

dire "# $(sw_vers -productVersion), $(uname -m)"
A=$D/Glucose.app; deballer "$A"
dire "## La signature"
montrer codesign -dv "$A"; codesign --verify --strict "$A" 2>> "$R"; juger $? "la signature est entière"
[ "$(lipo -archs "$A/Contents/MacOS/glucose" | tr ' ' '\n' | sort | tr '\n' ' ')" = "arm64 x86_64 " ]; juger $? "les deux puces y sont"

dire "## Ouverte, un texte écrit"
touch "$D/avant"; ouvrir "$A" ouverte; tourne "$A"; juger $? "elle s'ouvre"
ecrire motsdumac 600 520; fermer "$A"
F=$(ecrit motsdumac); [ -n "$F" ]; juger $? "le texte est dans son fichier ${F:-}"

dire "## Rouverte, un autre à la suite"
ouvrir "$A" rouverte; tourne "$A"; juger $? "elle se rouvre"
# Le fichier garde la différence avec « Nouveau texte » : un mot qui finit comme lui n'y serait pas entier.
ecrire second 300 540; fermer "$A"
[ -n "$F" ] && grep -qa motsdumac "$F" && grep -qa second "$F"; juger $? "le même document porte les deux textes"

dire "## Remplacée par la suivante"
rm -rf "$A"; deballer "$A"; ouvrir "$A" suivante; tourne "$A"; juger $? "elle s'ouvre sans question"; fermer "$A"

dire "## Venue d'internet"
spctl --status 2>&1 | grep -q enabled; juger $? "la garde d'Apple est en marche"
# Les mots français de cette fenêtre, lus dans le système : la page de téléchargement les cite.
dire "- en français :"; python3 - <<'P' 2>&1 | head -12 | tee -a "$R"
import glob, plistlib
VUS = ("free of malware that may harm", "Not Opened", "Move to Trash", "Done")
for f in sorted(glob.glob("/System/Library/CoreServices/CoreServicesUIAgent.app/Contents/Resources/**/*", recursive=True)):
    if not f.endswith((".loctable", "en.lproj/Localizable.strings")):
        continue
    t = plistlib.load(open(f, "rb"))
    en, fr = (t.get(l, {}) for l in ("en", "fr")) if f.endswith(".loctable") else (t, plistlib.load(open(f.replace("/en.", "/fr."), "rb")))
    for cle, mots in en.items():
        if isinstance(mots, str) and any(v == mots or (len(v) > 8 and v in mots) for v in VUS):
            print("  -", mots.replace("\n", " "), "->", str(fr.get(cle)).replace("\n", " "))
P
X=$D/internet/Glucose.app; deballer "$X"; d_internet "$X"; ouvrir "$X" internet
# La fenêtre d'Apple met parfois une demi-minute à venir.
for _ in 1 2 3 4 5 6; do MOTS=$(mots_d_apple); [ -n "$MOTS" ] && break; sleep 5; done; capture internet; dire "- ce qu'Apple dit : $([ -n "$MOTS" ] && echo "$MOTS" | head -c 400 || echo "pas lu sur cette machine, voir la capture")"
! tourne "$X"; juger $? "elle attend l'accord de la personne"
! { echo "$MOTS"; spctl --assess --type execute -vv "$X" 2>&1; } | grep -qiE "damaged|endommag|invalid"; juger $? "rien ne la dit endommagée"
fermer "$X"
exit $RATE
