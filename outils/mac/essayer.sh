#!/usr/bin/env bash
# **Les cinq questions d'une application pour Mac**, posées à une vraie machine : `essayer.sh <binaire> <dossier neuf>`.
# Un essai, pas une épreuve : il dit ce qu'il voit, et ne tombe pas. À lancer sur une machine qu'on jette ensuite.
set -u
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); D=$2; VU=$D/vu; ICI=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$VU"; R=${GITHUB_STEP_SUMMARY:-$VU/resume.md}
dire() { echo "$*" | tee -a "$R"; }
montrer() { dire '```'; "$@" 2>&1 | head -25 | tee -a "$R"; dire "code ${PIPESTATUS[0]}"; dire '```'; }
capture() { screencapture -x -C "$VU/$1.png" && sips -Z 1400 "$VU/$1.png" > /dev/null; }
tourne() { pgrep -f "$1/Contents/MacOS/" > /dev/null && echo oui || echo non; }
# Au plus tant de secondes : une question d'Apple à l'écran fait attendre `open` et `osascript` sans fin.
borne() { local s=$1; shift; perl -e 'alarm shift; exec @ARGV' "$s" "$@"; }
fenetres() { borne 10 osascript -e 'tell application "System Events" to get name of every window of (every process whose name contains "lucose")' 2>&1; }

# Une application entière : son nom, sa version. Signée ad hoc, sans identité.
batir() {
  local app=$1 version=$2; rm -rf "$app"; mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
  cp "$BIN" "$app/Contents/MacOS/glucose"
  local i="$D/Glucose.iconset"; mkdir -p "$i"
  for t in 16 32 128; do sips -z $t $t "$ICI/../../crates/glucose-desktop/assets/icone-128.png" --out "$i/icon_${t}x$t.png" > /dev/null; done
  iconutil -c icns "$i" -o "$app/Contents/Resources/Glucose.icns"
  cat > "$app/Contents/Info.plist" <<P
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>app.glucose.essai</string>
<key>CFBundleName</key><string>Glucose</string>
<key>CFBundleExecutable</key><string>glucose</string>
<key>CFBundleIconFile</key><string>Glucose</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>LSMinimumSystemVersion</key><string>11.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
  codesign --force --deep --sign - "$app"
}
d_internet() { xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;$(uuidgen)" "$1"; }
# Ouvre, regarde, ferme. La question d'Apple, s'il y en a une, est sur la capture ; ses mots sont dits à côté.
ouvrir() {
  borne 15 open "$1" > "$VU/$2.txt" 2>&1 & local p=$!; sleep 12; capture "$2"; wait $p
  dire "- \`open\` : code $? (142 : il attendait encore une réponse) $(head -c 300 "$VU/$2.txt")"
  dire "- elle tourne : **$(tourne "$1")** ; ses fenêtres : $(fenetres)"
  dire "- ce qu'Apple dit : $(borne 10 osascript -e 'tell application "System Events" to get value of every static text of every window of process "CoreServicesUIAgent"' 2>&1 | head -c 400)"
}
fermer() { pkill -f "$1/Contents/MacOS/"; killall CoreServicesUIAgent 2> /dev/null; sleep 3; }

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
let codes: [Character: CGKeyCode] = ["a": 0, "s": 1, "d": 2, "c": 8, "t": 17, "o": 31, "u": 32, "m": 46]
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

dire "# $(sw_vers -productVersion), $(uname -m)"
dire "## 1. La garde d'Apple"; montrer spctl --status; montrer csrutil status
if ! spctl --status 2>&1 | grep -q enabled; then
  dire "Éteinte : on essaie de la remettre."; montrer sudo spctl --global-enable; montrer sudo spctl --master-enable; montrer spctl --status
fi

A=$D/Glucose.app; batir "$A" 0.0.1
dire "## 2. Bâtie ici, ouverte"; montrer codesign -dv "$A"; ouvrir "$A" 2-ouverte

dire "## 4. Un texte écrit, puis rouvert"
touch "$D/avant"
# Le premier clic amène la question du journal technique : elle se referme sans réponse, et rien ne part.
"$D/main" clic 700 600; sleep 2; capture 4-question; "$D/main" echap; sleep 1; "$D/main" taper t; sleep 1; capture 4-outil; "$D/main" clic 600 520; sleep 1; capture 4-clic
"$D/main" taper motsdumac; sleep 1; capture 4-tape; "$D/main" echap; sleep 6; capture 4-ecrit; fermer "$A"
dire "- dans ses fichiers : $(find "$HOME" -name '*.glucose*' -newer "$D/avant" -not -path '*/work/*' 2> /dev/null | while read -r f; do echo "$f : $(grep -ac motsdumac "$f")"; done | head -5 | tr '\n' ' ')"
ouvrir "$A" 4-rouverte; fermer "$A"

dire "## 5. Remplacée par la suivante"
B=$D/suivante/Glucose.app; batir "$B" 0.0.2; rm -rf "$A"; mv "$B" "$A"; ouvrir "$A" 5-suivante; fermer "$A"

dire "## 3. Venue d'internet"
for sorte in adhoc sans-signature cassee; do
  X=$D/$sorte/Glucose.app; batir "$X" 0.0.1
  [ $sorte = sans-signature ] && codesign --remove-signature "$X"
  [ $sorte = cassee ] && echo "de trop" >> "$X/Contents/Info.plist"
  d_internet "$X"; dire "### $sorte"
  montrer spctl --assess --type execute -vv "$X"; montrer syspolicy_check distribution "$X"; ouvrir "$X" "3-$sorte"; fermer "$X"
done
exit 0
