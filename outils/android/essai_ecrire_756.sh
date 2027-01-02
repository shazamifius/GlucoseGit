#!/usr/bin/env bash
# **Écrire de loin, et se voir écrire** (🐞 613, fiche 756), clavier ouvert : on recule, on pose un texte tout en bas, la vue s'approche
# et le montre au-dessus du clavier ; fini, elle est revenue au pixel. Puis le même texte, rouvert par le bouton « Écrire ».
# Efface les données de Glucose sur ce téléphone. Regarder `2-ecrit.png` (le mot, lisible, au-dessus du clavier) et `tout.png`.
#
#   GLUCOSE_TELEPHONE=… bash outils/android/essai_ecrire_756.sh <dossier>
set -u
[ $# -eq 1 ] && [ -n "${GLUCOSE_TELEPHONE:-}" ] || { sed -n '2,7p' "$0"; exit 2; }
D=$1; mkdir -p "$D"; ICI=$(cd "$(dirname "$0")" && pwd); A=com.glucose.app
T() { bash "$ICI/telephone_virtuel.sh" "$@"; }
sh_() { T adb shell "$@" 2>/dev/null | tr -d '\r'; }
faux=0
juge() { if [ "$1" = oui ]; then echo "OUI  $2"; else echo "NON  $2"; faux=1; fi; }
# Le haut du tableau, sans la barre du système ni l'heure : le mot de bienvenue y est, et rien ne s'y écrit.
meme() { python3 -I - "$D/$1.png" "$D/$2.png" <<'PY'
import sys, zlib, struct
def lire(p):
    b = open(p, "rb").read(); i, z = 8, b""
    while i < len(b):
        n, t = struct.unpack(">I4s", b[i:i+8]); d = b[i+8:i+8+n]; i += 12 + n
        if t == b"IHDR": l, h, _, c = struct.unpack(">IIBB", d[:10])
        if t == b"IDAT": z += d
    o = {2: 3, 6: 4}[c]; r, k = zlib.decompress(z), l * o; p0, L = bytearray(k), []
    for y in range(h):
        f, x = r[y*(k+1)], bytearray(r[y*(k+1)+1:(y+1)*(k+1)])
        for q in range(k):
            a = x[q-o] if q >= o else 0; u = p0[q]; e = p0[q-o] if q >= o else 0
            if f == 1: x[q] = x[q] + a & 255
            elif f == 2: x[q] = x[q] + u & 255
            elif f == 3: x[q] = x[q] + (a + u) // 2 & 255
            elif f == 4:
                s = a + u - e; m = min((abs(s-a), 0, a), (abs(s-u), 1, u), (abs(s-e), 2, e))[2]; x[q] = x[q] + m & 255
        L.append(bytes(x)); p0 = x
        if y > 900: break
    return L[260:900]
a, b = lire(sys.argv[1]), lire(sys.argv[2]); n = sum(x != y for x, y in zip(a, b))
print("oui" if n == 0 else f"{n} lignes changent")
PY
}

T adb root > /dev/null 2>&1; sleep 2; T adb wait-for-device
sh_ am force-stop $A; sh_ pm clear $A > /dev/null; T adb logcat -c
sh_ am start -n $A/.MainActivity > /dev/null; sleep 6
sh_ input tap 540 1665; sleep 1  # « Journal technique ? » : non
for _ in 1 2 3 4; do sh_ input keycombination 113 69; sleep 0.4; done; sleep 1.5; T capture "$D/0-de-loin.png"
sh_ input keyevent 48; sleep 0.5; sh_ input tap 540 1900; sleep 2.5; T capture "$D/1-ouvert.png"
sh_ input text maliste; sleep 1.5; T capture "$D/2-ecrit.png"
# Le premier « Retour » ne ferme que le clavier ; le second finit la saisie.
sh_ input keyevent 4; sleep 1; sh_ input keyevent 4; sleep 2.5; T capture "$D/3-fini.png"
m=$(meme 0-de-loin 3-fini); juge "${m%% *}" "fini, la vue est revenue au pixel : $m"
m=$(meme 0-de-loin 2-ecrit); juge "$([ "$m" = oui ] && echo non || echo oui)" "pendant qu'on écrit, elle s'était approchée"
sh_ input tap 200 700; sleep 1; sh_ input tap 560 1910; sleep 1; sh_ input tap 526 2107; sleep 2.5; T capture "$D/4-rouvert.png"
sh_ input keyevent 4; sleep 1; sh_ input keyevent 4; sleep 2.5; T capture "$D/5-referme.png"
m=$(meme 3-fini 5-referme); juge "${m%% *}" "rouvert par « Écrire », puis refermé : revenue encore : $m"

# Ce qui se regarde : un texte plus haut que l'écran, sa dernière ligne visible ; un bloc tout en bas ; l'appareil tourné en écrivant.
sh_ input tap 200 700; sleep 1; sh_ input keyevent 48; sleep 0.5; sh_ input tap 540 2050; sleep 2.5
for k in $(seq 26); do sh_ "input text ligne$k; input keyevent 66"; done; sleep 1.5; T capture "$D/6-plus-haut-que-l-ecran.png"
sh_ input keyevent 4; sleep 1; sh_ input keyevent 4; sleep 2.5; T capture "$D/7-revenu.png"
m=$(meme 5-referme 7-revenu); juge "${m%% *}" "un texte plus haut que l'écran, puis fini : revenue : $m"
sh_ input tap 200 700; sleep 1; sh_ input keyevent 48; sleep 0.5; sh_ input tap 300 500; sleep 2.5; sh_ input text avant; sleep 1
sh_ settings put system accelerometer_rotation 0; sh_ settings put system user_rotation 1; sleep 3.5; sh_ input text apres; sleep 1; T capture "$D/8-tourne.png"
sh_ input keyevent 4; sleep 1; sh_ input keyevent 4; sleep 2.5; T capture "$D/9-tourne-fini.png"
sh_ settings put system user_rotation 0; sleep 3.5; T capture "$D/a-redresse.png"
T adb logcat -d -s Glucose | grep -i panic && faux=1
exit $faux
