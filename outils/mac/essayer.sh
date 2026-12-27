#!/usr/bin/env bash
# **Les cinq questions d'une application pour Mac**, posées à une vraie machine : `essayer.sh <binaire> <dossier neuf>`.
# Un essai, pas une épreuve : il dit ce qu'il voit, et ne tombe pas. À lancer sur une machine qu'on jette ensuite.
set -u
BIN=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); D=$2; VU=$D/vu; ICI=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$VU"; R=${GITHUB_STEP_SUMMARY:-$VU/resume.md}
dire() { echo "$*" | tee -a "$R"; }
montrer() { dire '```'; "$@" 2>&1 | head -25 | tee -a "$R"; dire "code ${PIPESTATUS[0]}"; dire '```'; }
capture() { screencapture -x "$VU/$1.png" && sips -Z 1400 "$VU/$1.png" > /dev/null; }
tourne() { pgrep -f "$1/Contents/MacOS/" > /dev/null && echo oui || echo non; }
fenetres() { osascript -e 'tell application "System Events" to get name of every window of (every process whose name contains "lucose")' 2>&1; }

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
# Ouvre, regarde, ferme.
ouvrir() {
  open "$1" > "$VU/$2.txt" 2>&1; dire "- \`open\` : code $? $(head -c 300 "$VU/$2.txt")"; sleep 12; capture "$2"
  dire "- elle tourne : **$(tourne "$1")** ; ses fenêtres : $(fenetres)"
}
fermer() { pkill -f "$1/Contents/MacOS/"; sleep 2; osascript -e 'tell application "System Events" to key code 53' > /dev/null 2>&1; sleep 1; }

dire "# $(sw_vers -productVersion), $(uname -m)"
dire "## 1. La garde d'Apple"; montrer spctl --status; montrer csrutil status
if ! spctl --status 2>&1 | grep -q enabled; then
  dire "Éteinte : on essaie de la remettre."; montrer sudo spctl --global-enable; montrer sudo spctl --master-enable; montrer spctl --status
fi

A=$D/Glucose.app; batir "$A" 0.0.1
dire "## 2. Bâtie ici, ouverte"; montrer codesign -dv "$A"; ouvrir "$A" 2-ouverte

dire "## 4. Un texte écrit, puis rouvert"
osascript > "$VU/4-frappe.txt" 2>&1 <<'S'
tell application "System Events"
  set p to first process whose name contains "lucose"
  set frontmost of p to true
  delay 1
  set {x, y} to position of window 1 of p
  set {l, h} to size of window 1 of p
  keystroke "t"
  delay 0.5
  click at {x + (l div 2), y + (h * 3 div 4)}
  delay 1
  keystroke "motsdumac"
  delay 1
  key code 53
end tell
S
dire "- la frappe : code $? $(head -c 300 "$VU/4-frappe.txt")"; sleep 2; capture 4-ecrit; fermer "$A"
dire "- dans ses fichiers : $(grep -rla motsdumac "$HOME/Library/Application Support" 2>/dev/null | head -5 | tr '\n' ' ')"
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
