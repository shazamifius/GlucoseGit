#!/usr/bin/env bash
# **L'application Glucose pour Mac**, un seul fichier pour les deux puces : `construire.sh <version> <dossier> <programme>…`,
# un programme par puce. Rend `Glucose_<version>_mac.zip`. Se lance sur un Mac.
#
# Signée « ad hoc », sans identité : Apple ne connaît pas Glucose, et le dit à la première ouverture. La signature n'en est pas
# moins nécessaire : une puce Apple n'ouvre rien qui n'en porte pas, et une application changée après sa signature se dit
# « endommagée ». Elle se pose donc en dernier, et se vérifie sur ce qui sort de l'archive.
set -euo pipefail
ICI=$(cd "$(dirname "$0")" && pwd); VERSION=$1; mkdir -p "$2"; SORTIE=$(cd "$2" && pwd); shift 2
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
APP=$D/Glucose.app; DEDANS=$APP/Contents; mkdir -p "$DEDANS/MacOS" "$DEDANS/Resources"
lipo -create "$@" -output "$DEDANS/MacOS/glucose"
cp "$ICI/glucose.icns" "$DEDANS/Resources/Glucose.icns"
# Apple veut trois nombres : la bêta n'y entre pas, elle se lit dans la version courte.
sed -e "s/@VERSION@/$VERSION/" -e "s/@NOMBRES@/${VERSION%%-*}/" "$ICI/Info.plist" > "$DEDANS/Info.plist"
plutil -lint "$DEDANS/Info.plist"
codesign --force --sign - "$APP"
ZIP=$SORTIE/Glucose_${VERSION}_mac.zip; rm -f "$ZIP"
ditto -c -k --norsrc --noextattr --keepParent "$APP" "$ZIP"
ditto -x -k "$ZIP" "$D/relu"
codesign --verify --strict --verbose=2 "$D/relu/Glucose.app"
echo "$ZIP : $(du -h "$ZIP" | cut -f1), $(lipo -archs "$D/relu/Glucose.app/Contents/MacOS/glucose")"
