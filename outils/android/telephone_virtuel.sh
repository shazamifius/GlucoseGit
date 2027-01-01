#!/usr/bin/env bash
# **Le téléphone virtuel de ce poste** (fiche 171) : un Android 16 x86_64 sans fenêtre, pour
# éprouver Glucose au téléphone sans téléphone — rien ne s'affiche à l'écran.
#
#   bash outils/android/telephone_virtuel.sh demarrer          # le crée s'il n'existe pas, le lance
#   bash outils/android/telephone_virtuel.sh construire        # l'APK x86_64 (construire.sh)
#   bash outils/android/telephone_virtuel.sh installer [apk]   # installe et lance Glucose
#   bash outils/android/telephone_virtuel.sh capture <f.png>
#   bash outils/android/telephone_virtuel.sh adb <arguments…>  # tout le reste : input, logcat…
#   bash outils/android/telephone_virtuel.sh arreter
#
# **Un second téléphone, à côté** : `GLUCOSE_TELEPHONE=5556` en crée un autre, sur ce port, dans `target/` de
# cette copie du dépôt — celui de l'autre atelier n'est pas touché. L'effacer après : il pèse des gigaoctets.
#
# **Un autre Android** : `GLUCOSE_ANDROID=33` donne Android 13, celui de son téléphone (36 par défaut, Android 16),
# toujours sur un second téléphone. Son SDK vit dans `target/` lui aussi.
#
# **Un téléphone à l'étroit** : `GLUCOSE_TELEPHONE_MO=2048 … demarrer`, sa mémoire (4 096 Mo par défaut).
# **Un écran plus vif** : `GLUCOSE_TELEPHONE_HZ=120 … demarrer`, ses battements par seconde (60 par défaut).
#
# Le SDK vient de `sdk.nix` (`~/.cache/glucose-android/sdk`, construit au premier appel) ; le
# téléphone vit dans `~/.cache/glucose-android/avd`. Ses gestes : `adb shell input tap x y`,
# `input text`, `input keycombination 113 50` (Ctrl+V : Glucose colle comme au bureau).
set -euo pipefail
RACINE="$(cd "$(dirname "$0")/../.." && pwd)"
CACHE="$HOME/.cache/glucose-android"
LIEN="$CACHE/sdk"
API="${GLUCOSE_ANDROID:-36}"
[ "$API" = 36 ] || { LIEN="$RACINE/target/sdk-android-$API"; mkdir -p "$RACINE/target"; }
if [ ! -e "$LIEN" ]; then
  mkdir -p "$CACHE"
  (cd "$RACINE" && nix build --impure --expr "import ./outils/android/sdk.nix { android = \"$API\"; }" -o "$LIEN")
fi
export ANDROID_HOME="$LIEN/libexec/android-sdk"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
PORT="${GLUCOSE_TELEPHONE:-5554}"
[ "$API" = 36 ] || [ "$PORT" != 5554 ] || { echo "un autre Android vit sur un second téléphone : GLUCOSE_TELEPHONE=5556" >&2; exit 2; }
MAISON="$CACHE"
[ "$PORT" = 5554 ] || { MAISON="$RACINE/target/telephone-$PORT"; mkdir -p "$MAISON"; }
export ANDROID_AVD_HOME="$MAISON/avd"
export ANDROID_SERIAL="emulator-$PORT"
export ANDROID_EMULATOR_HOME="$CACHE"
ADB="$ANDROID_HOME/platform-tools/adb"
IMAGE="system-images;android-$API;google_apis;x86_64"
NOM=glucose
[ "$API" = 36 ] || NOM="glucose-$API"

case "${1:-}" in
demarrer)
  mkdir -p "$ANDROID_AVD_HOME"
  if [ ! -d "$ANDROID_AVD_HOME/$NOM.avd" ]; then
    echo no | "$LIEN/bin/avdmanager" create avd -n "$NOM" -k "$IMAGE" -d pixel_6
  fi
  # Sans fenêtre, sans son, sans instantané : chaque démarrage part propre. La carte graphique
  # passe par SwiftShader (le processeur) : le rendu du téléphone ne dépend pas de celle du PC.
  nohup "$ANDROID_HOME/emulator/emulator" -avd "$NOM" -no-window -no-audio -no-boot-anim \
    -no-snapshot -gpu swangle_indirect -memory "${GLUCOSE_TELEPHONE_MO:-4096}" -vsync-rate "${GLUCOSE_TELEPHONE_HZ:-60}" -port "$PORT" > "$MAISON/emulateur.txt" 2>&1 &
  echo $! > "$MAISON/emulateur.pid"
  # Borné : un émulateur qui n'a pas pris son port reste invisible d'adb pour toujours.
  FIN=$((SECONDS + 240))
  until [ "$("$ADB" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ]; do
    [ $SECONDS -lt $FIN ] || { echo "le téléphone virtuel ne répond pas après 4 min : $MAISON/emulateur.txt" >&2; exit 1; }
    sleep 2
  done
  echo "téléphone virtuel prêt"
  ;;
construire)
  # La bibliothèque standard d'Android se compile depuis ses sources, comme `verifier_cibles.sh`
  # le fait (sans second Rust) ; `cargo-ndk` et Gradle 9 viennent de nixpkgs.
  export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/29.0.14206865"
  cd "$RACINE"
  sources=$(nix build --inputs-from . nixpkgs#rustPlatform.rustLibSrc --print-out-paths --no-link)
  outils=$(nix build --inputs-from . nixpkgs#cargo-ndk nixpkgs#gradle_9 --print-out-paths --no-link \
    | sed 's|$|/bin|' | paste -sd:)
  # Une bibliothèque standard compilée ici n'a pas les sources C de `compiler-builtins` : le TLS
  # émulé d'Android (`__emutls_get_address`) n'y est pas, et `-nodefaultlibs` écarte les builtins
  # du NDK qui le portent — Glucose ne se chargeait pas (25/11). On les nomme à l'édition de liens.
  builtins=$(echo "$ANDROID_NDK_HOME"/toolchains/llvm/prebuilt/linux-x86_64/lib/clang/*/lib/linux/libclang_rt.builtins-x86_64-android.a)
  # Le PATH de `nix develop` (son Rust), puis ces outils : il se compose à l'intérieur.
  CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS="-Clink-arg=$builtins" \
  OUTILS="$outils" RUSTC_BOOTSTRAP=1 __CARGO_TESTS_ONLY_SRC_ROOT="$sources" \
    CARGO_UNSTABLE_BUILD_STD=std,panic_abort GLUCOSE_PROCESSEURS=x86_64 \
    bash outils/borne.sh nix develop -c bash -c 'PATH="$OUTILS:$PATH" exec bash outils/android/construire.sh'
  ;;
installer)
  apk="${2:-$RACINE/android/app/build/outputs/apk/debug/app-debug.apk}"
  "$ADB" install -r "$apk"
  "$ADB" shell am start -n com.glucose.app/.MainActivity
  ;;
capture) "$ADB" exec-out screencap -p > "$2" ;;
adb) shift; "$ADB" "$@" ;;
arreter)
  "$ADB" emu kill 2>/dev/null || true
  # Attendre sa mort : tant qu'il vit, il tient son port, et le suivant démarrerait sans adb, qu'on attendrait pour rien.
  if [ -e "$MAISON/emulateur.pid" ]; then
    P="$(cat "$MAISON/emulateur.pid")"; kill "$P" 2>/dev/null || true
    for _ in $(seq 60); do kill -0 "$P" 2>/dev/null || break; sleep 0.5; done
    kill -9 "$P" 2>/dev/null || true
  fi
  rm -f "$MAISON/emulateur.pid"
  ;;
*) sed -n 2,21p "$0"; exit 2 ;;
esac
