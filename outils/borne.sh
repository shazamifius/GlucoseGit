#!/usr/bin/env bash
# **Borner une commande lourde** (fiche 110). Le 12/11/2026, `cargo test --workspace` a lancé huit
# compilations à la fois ; la mémoire (7,6 Go) a débordé dans le swap compressé (zram), où Linux ne
# tue rien tant que le swap répond : sa machine est restée figée de 14 h 36 à 17 h 05, jusqu'à ce
# que le noyau tue enfin un `rustc` d'un gigaoctet. « Une seule grosse compilation à la fois » était
# respecté en apparence — une seule commande `cargo` en lance une par cœur.
#
#   bash outils/borne.sh <commande> [arguments…]
#   bash outils/borne.sh nix develop -c cargo test --workspace --no-fail-fast
#   GLUCOSE_DEVANT=1 bash outils/borne.sh …   (une version à sortir : la prochaine place libre)
#   (jamais « GLUCOSE_VERSION » : c'est la version que porte l'APK, et la commande lancée la lirait)
#
# La commande vit dans sa propre part de mémoire (un « scope » de systemd), sans swap. Ce qui la
# dépasse meurt seul, en une seconde (code 137, ou 143 pour la commande entière). Prouvé le 12/11 :
# 400 Mo demandés dans une borne de 200 Mo, tués en 0,6 s. **Un `rustc` tué peut laisser son crate
# à moitié écrit** : la compilation suivante le réutilise et l'édition de liens tombe sur des
# « undefined reference » (le 19/11) — `cargo clean -p <crate>`, puis recompiler.
#
# **La part se mesure à ce que la machine laisse au lancement** (fiche 122), pas à sa taille : la
# plus petite de 60 % de sa mémoire et de `MemAvailable` — « an estimate of how much memory is
# available for starting new applications, without swapping » (la documentation du noyau,
# `proc.rst`) — moins un gigaoctet laissé à son bureau. Le 19/11 à 9 h 36, la borne fixe de 60 %
# (4,8 Go) a été prise alors que Brave, Glucose et VS Code tenaient déjà 3 Go : 1,7 Go de son
# bureau sont partis dans le swap, la mémoire était en pression 11 % du temps (`/proc/pressure`),
# et son écran est tombé à une image par seconde — la borne protégeait la machine d'une compilation
# seule, pas de lui. Le gigaoctet est un **nombre de ressenti** : de quoi ouvrir un onglet ou poser
# une image pendant que ça compile (valeurs essayées : 1 Go, le 19/11).
#
# Cargo n'y lance que ce que la borne peut tenir : **une compilation par 2,5 Go de borne**. Le
# `rustc` qui compile les épreuves du bureau monte à 2,4 Go (tué par sa borne le 19/11 à 10 h 46,
# deux comme lui dans 4 Go : `anon-rss:2417076kB` au journal du noyau) ; le 12/11, un `rustc` du
# bureau en tenait 1,08. Moins d'une : la commande ne part pas, et le dit — mieux vaut attendre
# que l'étouffer. Les épreuves gardent la moitié des cœurs. L'appelant qui les a déjà réglés garde
# ses réglages ; `nice` laisse la main à ce qu'il fait pendant ce temps.
#
# **Le disque aussi** (fiche 171). Cargo ne retire jamais un ancien exécutable : chaque suite en
# ajoute un exemplaire de chaque exemple et de chaque épreuve. Le 25/11, `target/debug/examples`
# pesait 101 Go (une trentaine d'exemplaires de chaque exemple), `target/` 160 Go, et le disque s'est
# rempli pendant une suite (« No space left on device » à l'édition de liens) — or c'est aussi le
# disque où le Glucose installé écrit. Avant chaque commande, **seul le plus récent de chaque exécutable
# reste**, et un plus ancien redevenu utile se recompile. « Le même », c'est la même unité de Cargo,
# lue dans son dossier d'empreinte (`.fingerprint/<caisse>-<hachage>/<unité>`, le hachage de
# l'exécutable) — jamais le nom du fichier : les épreuves d'une bibliothèque, son programme et les
# épreuves de son programme portent tous `glucose_desktop-<hachage>`, et n'en garder qu'un en
# recompilerait deux à chaque suite. Ce qu'aucune empreinte ne nomme ne se touche pas, ni les
# bibliothèques : deux exemplaires d'une même caisse y vivent légitimement.
set -u
[ $# -ge 1 ] || { echo "usage : borne.sh <commande> [arguments…]" >&2; exit 2; }
garder_le_plus_recent() {
    {
        find "$1/.fingerprint" -mindepth 2 -maxdepth 2 -type f -regextype posix-extended \
            -regex '.*/[^/]+-[0-9a-f]{16}/(bin|test|example|bench)-[^./]+' -printf 'U %h/%f\n'
        find "$1/deps" "$1/examples" -maxdepth 1 -type f -executable -regextype posix-extended \
            -regex '.*-[0-9a-f]{16}' -printf 'X %T@ %p\n' 2>/dev/null | sort -k2 -rn
    } | awk '$1 == "U" { n = split($2, a, "/"); d = a[n - 1]
                         unite[substr(d, length(d) - 15)] = substr(d, 1, length(d) - 17) "/" a[n]; next }
             { h = substr($3, length($3) - 15); if ((h in unite) && vu[unite[h]]++) print $3 }' \
        | xargs -r -d '\n' rm -f --
}
racine="$(cd "$(dirname "$0")/.." && pwd)"
# **Ce que chaque commande prend de la machine** : une ligne par commande dans `target/.borne-journal` du dépôt principal. La
# file n'en laisse passer qu'une à la fois ; cette ligne dit si elle remplit la machine, ou si une autre aurait tenu à côté.
# Date, secondes d'attente, durée, secondes de processeur (douze cœurs pleins : douze par seconde), mémoire au plus haut (Mo),
# sorte, code de sortie, arbre, commande.
sorte() {
    case " $* " in
    *bench*|*banc*|*singe*|*mesure*|*telephone*|*tours*) echo mesure ;;
    *suite.sh*) echo suite ;;
    *saboter.py*) echo sabotages ;;
    *" cargo test "*|*unittest*) echo épreuves ;;
    *" cargo build "*|*" cargo check "*|*" cargo clippy "*|*construire*|*verifier_cibles*) echo compiler ;;
    *) echo autre ;;
    esac
}
noter() {
    local fini processeur
    fini=$(date +%s)
    times > "$part"  # lu par ce programme-ci, sans tube : un programme né du sien n'aurait aucun enfant à compter
    processeur=$(awk 'NR == 2 { gsub(",", "."); split($1, u, /[ms]/); split($2, s, /[ms]/)
                                printf "%d", u[1] * 60 + u[2] + s[1] * 60 + s[2] }' "$part")
    printf '%s\t%d\t%d\t%d\t%d\t%s\t%d\t%s\t%s\n' "$(date '+%F %T')" $((servie - demande)) $((fini - servie)) \
        "$processeur" "$(cat "$memoire")" "$(sorte "$@")" "$code" "$(basename "$racine")" \
        "$(printf '%s' "$*" | tr '\n\t' '  ' | cut -c1-160)" >> "$principal/target/.borne-journal"
}

# **Deux places pour compiler, la machine entière pour mesurer** (fiche 745). Une seule commande à la fois laissait 3,6 cœurs
# occupés sur 12 et 7,8 Go sur 31, et 15 heures d'attente pour 3,3 heures de travail. Une compilation, une épreuve ou un
# sabotage partagent donc la machine à deux, la moitié de la mémoire chacun. Tout le reste la prend entière : un banc, le singe,
# un pilote, la suite, et ce qu'on ne reconnaît pas. Un script se juge à ce qu'il contient.
ce_qu_elle_lance() {
    local mot texte=" $* "
    for mot in "$@"; do
        case "$mot" in
        */borne.sh|*/dernier_rang.sh) ;;
        *.sh) [ -f "$mot" ] && texte="$texte $(grep -v '^[[:space:]]*#' -- "$mot" | tr '\n' ' ') " ;;
        esac
    done
    # Un fichier de sabotages n'est pas un programme : le 02/01, « telephone-72.json » a pris la machine entière, et le troisième
    # poste a attendu vingt minutes.
    texte=$(printf '%s' "$texte" | sed -E 's#outils/sabotages/(\{[^}]*\}|[^[:space:]{}]*)(\.json)?##g')
    texte=${texte//glucose-bancs/}
    printf '%s' "${texte//banc-arbre/}"
}
se_partage() {
    [ -z "${GLUCOSE_SEULE:-}${GLUCOSE_NUIT:-}" ] || return 1
    case "$1" in
    *bench*|*banc*|*singe*|*mesure*|*pilote*|*telephone*|*suite.sh*|*adb*) return 1 ;;
    *" cargo test "*|*" cargo build "*|*" cargo check "*|*" cargo clippy "*|*saboter.py*|*verifier_cibles*) return 0 ;;
    esac
    return 1
}
lance=$(ce_qu_elle_lance "$@")
# **Des sabotages un par un ne partent plus** : une compilation chacun, là où `--ensemble` n'en fait qu'une pour tous.
if [[ $lance =~ saboter\.py[[:space:]]+[^-[:space:]] ]]; then
    echo "borne.sh : des sabotages un par un recompilent pour chacun ; « saboter.py --ensemble … » les joue tous en une" \
         "compilation. Rien n'est lancé." >&2
    exit 2
fi
partage=${GLUCOSE_BORNE_PARTAGE:-}
[ -z "${GLUCOSE_BORNE_TENUE:-}" ] && se_partage "$lance" && partage=1
export GLUCOSE_BORNE_PARTAGE=$partage

# **La nuit cède la place** (fiche 430) : quand aucune session ne travaille, ce poste joue les fuzz
# et le singe (`outils/relais/nuit.py`) ; toute commande bornée qui n'est pas la sienne (marquée
# GLUCOSE_NUIT), c'est-à-dire une compilation ou une suite de l'atelier, l'arrête d'abord. Sa partie
# en cours ne compte pas ; il le sait (TERM). Le groupe a cinq secondes pour partir, puis il est tué.
# **Un seul verrou pour tous les arbres** (fiche 454) : le second atelier compile dans sa copie, avec son `target/`, donc sans le
# verrou de Cargo. Le verrou et la nuit sont ceux du dépôt principal ; le noyau rend le verrou si la commande est tuée.
principal=$(git -C "$racine" rev-parse --path-format=absolute --git-common-dir 2>/dev/null)
principal=${principal%/.git}
[ -d "$principal" ] || principal=$racine
nuit="$principal/target/nuit/pid"
# Un numéro laissé par une nuit tuée peut désigner un autre groupe : seul celui de nuit.py est visé.
# Un numéro dont le processus est parti n'écrit rien (🐞 200, fiche 437) : la redirection qui échoue
# parle avant `2>/dev/null` si elle le précède — l'ordre compte.
# **De jour, elle ne cède qu'à une mesure** (fiche 460) : lancée par `nuit.py jouer jour`, elle ne compile
# rien et ne prend que le temps dont personne ne veut, sur une part des cœurs. Ce qui partage la machine la
# laisse tourner ; ce qui la prend entière l'arrête.
# **Et à un poste qui attend son tour** (02/01) : le tiers des cœurs qu'elle prend, c'est autant que la file n'a pas.
la_nuit_cede() {
    local groupe
    [ -z "${GLUCOSE_NUIT:-}" ] && groupe=$(cat "$nuit" 2>/dev/null) && [ -n "$groupe" ] \
        && tr '\0' ' ' 2>/dev/null < "/proc/$groupe/cmdline" | grep -q "$1" \
        && kill -TERM -- "-$groupe" 2>/dev/null || return 0
    echo "borne.sh : la nuit de ce poste cède la place (fiche 430)" >&2
    for _ in $(seq 50); do kill -0 -- "-$groupe" 2>/dev/null || break; sleep 0.1; done
    kill -KILL -- "-$groupe" 2>/dev/null
    return 0
}
cede='nuit\.py jouer'
if [ -n "$partage" ]; then la_nuit_cede "$cede \$"; else la_nuit_cede "$cede"; fi
demande=$(date +%s)
# **Une version à sortir passe devant** : lancée avec `GLUCOSE_DEVANT=1`, elle prend la prochaine place libre, et n'arrête
# jamais celle qui tourne. Le 01/01, 25 minutes de vérifications d'une version en ont attendu 75. Une version attend la
# machine (9) en tenant la porte des versions (8) ; les autres l'attendent en tenant la file (7), une à la fois. Servie, une
# autre rend la machine si la porte est tenue, sans quitter la tête de la file : elle repasse juste après, et personne ne
# perd son rang. Le noyau rend les trois verrous de qui meurt en attendant.
a_son_tour() {
    [ -n "${GLUCOSE_DEVANT:-}" ] && return 0
    flock -s -n 8 && { flock -u 8; return 0; }
    flock -u 9; flock -u 5; flock -u 6
    return 1
}
# La machine, entière ou à deux. Partagée, il y faut aussi l'une des deux places : le noyau ne sait pas attendre la première de
# deux qui se libère, on regarde donc chaque seconde, et seul le premier de la file regarde.
la_machine() {
    [ -n "$partage" ] || { flock "$@" 9; return; }
    flock -s "$@" 9 || return 1
    until flock -n 5 || flock -n 6; do
        [ "${1:-}" != -n ] || { flock -u 9; return 1; }
        sleep 1
    done
}
arbre=$(git rev-parse --show-toplevel 2>/dev/null) || arbre=$racine
cible=${CARGO_TARGET_DIR:-$arbre/target}
if [ -z "${GLUCOSE_BORNE_TENUE:-}" ]; then  # une commande bornée en lance une autre : le verrou est déjà le sien
    mkdir -p "$principal/target" "$cible"
    # **Une seule par dossier de compilation**, avant de prendre rang : la seconde croirait la première tuée (la marque
    # « coupée »), et lui effacerait ses caisses. Elle attend ici sans tenir la file.
    exec 4> "$cible/.borne-dossier" 5> "$principal/target/.borne-place-1" 6> "$principal/target/.borne-place-2"
    flock -n 4 || {
        echo "borne.sh : une autre commande tient déjà le dossier $cible ; celle-ci attend son tour" >&2
        flock 4
    }
    exec 7> "$principal/target/.borne-file" 8> "$principal/target/.borne-version" 9> "$principal/target/.borne-verrou"
    rang=7
    [ -n "${GLUCOSE_DEVANT:-}" ] && rang=8
    # Celle qui tient la machine l'écrit, pour que celle qui attend dise qui, et depuis quand : le 25/12, une
    # épreuve sans fin l'a tenue 36 minutes, et rien ne le disait. Tuée, sa note reste, mais elle a rendu le
    # verrou : personne ne la lit.
    tenue="$principal/target/.borne-tenue"
    if ! { flock -n $rang && la_machine -n && a_son_tour; }; then
        { read -r pid; read -r depuis; read -r qui; } 2>/dev/null < "$tenue"
        if [ -n "${qui:-}" ] && kill -0 "$pid" 2>/dev/null; then
            echo "borne.sh : la machine est tenue depuis $(( ($(date +%s) - depuis) / 60 )) min par $qui" \
                 "(processus $pid) ; celle-ci attend son tour" >&2
        else
            echo "borne.sh : une autre commande bornée tourne (l'autre atelier ?) ; celle-ci attend son tour" >&2
        fi
        la_nuit_cede "$cede"
        flock $rang
        until la_machine && a_son_tour; do
            flock -s 8
            flock -u 8
        done
    fi
    exec 7>&- 8>&-
    printf '%s\n%s\n%s\n%s\n' "$$" "$(date +%s)" "« $(printf '%s' "$*" | tr '\n' ' ' | cut -c1-160) », dans $racine" "${partage:+à deux}" > "$tenue"
    export GLUCOSE_BORNE_TENUE=1
    premiere=1
    servie=$(date +%s)
fi
# **Un dossier de compilation, un seul arbre** (fiche 482). Cargo nomme nos caisses pareil d'un arbre à l'autre
# et juge leur fraîcheur aux dates : le code d'un arbre passe pour celui de l'autre, sans un mot. Le 22/12, des
# épreuves ont ainsi jugé un mélange. L'arbre s'écrit avant la commande (tuée, elle l'aura dit) ; la marque ne
# vaut que tant qu'il reste une de nos caisses compilées : `cargo clean -p` rend le dossier.
autre=$(cat "$cible/.borne-arbre" 2>/dev/null)
if [ -n "$autre" ] && [ "$autre" != "$arbre" ] \
    && { compgen -G "$cible/*/.fingerprint/glucose-*" || compgen -G "$cible/*/*/.fingerprint/glucose-*"; } >/dev/null; then
    echo "borne.sh : $cible porte le code compilé de $autre ; celui de $arbre s'y mélangerait (fiche 482)." \
         "Rien n'est lancé : prendre un autre CARGO_TARGET_DIR, ou d'abord, sans la borne :" \
         "cargo clean -p glucose-core -p glucose-math -p glucose-desktop -p glucose-android" >&2
    exit 75
fi
mkdir -p "$cible" && printf '%s\n' "$arbre" > "$cible/.borne-arbre"
# **Une compilation coupée ne sert plus à personne** (fiche 632). Un `rustc` tué laisse sa caisse et son cache
# incrémental à moitié écrits, et la compilation suivante les reprend : le 30/12, une session coupée en plein sabotage a
# fait tomber deux épreuves sur le code intact, puis l'édition de liens. La commande laisse donc une marque tant
# qu'elle vit ; une marque restée là dit qu'on l'a tuée, et nos caisses se recompilent. La nuit ne compile pas.
coupee="$cible/.borne-coupee"
[ -n "${GLUCOSE_NUIT:-}" ] && premiere=
if [ -n "${premiere:-}" ]; then
    if [ -e "$coupee" ]; then
        echo "borne.sh : la commande d'avant a été tuée ($(cat "$coupee")) ; nos caisses se recompilent (fiche 632)" >&2
        find "$cible" -maxdepth 4 \( -path '*/.fingerprint/glucose-*' -o -path '*/incremental/glucose_*' \) \
            -prune -exec rm -rf -- {} +
    fi
    printf '%s' "$*" | tr '\n' ' ' | cut -c1-160 > "$coupee"
fi
for profil in "$racine"/target/*/; do
    [ -d "$profil.fingerprint" ] && garder_le_plus_recent "${profil%/}"
done
# **Le cache incrémental** (🐞 196, fiche 426). `rustc` ne garde que la dernière session de chaque
# `incremental/<caisse>-<hachage>`, mais le hachage change avec l'ensemble des dépendances, la
# version d'une caisse ou le compilateur, et l'ancien dossier ne sert plus jamais : rien ne le
# retire (ni rustc, ni Cargo, dont le ramasse-miettes ne vide que `~/.cargo`, cargo#13136). Le
# 18/12, 121 Go, un jeu de dossiers par changement de `Cargo.lock` (sept depuis le 25/11). Ce que
# ni rustc ni Cargo n'ont touché depuis le dernier changement des dépendances ou du compilateur
# part : au pire, une caisse se recompile une fois en entier.
evenement=$(ls -t "$racine"/Cargo.lock "$racine"/flake.lock "$racine"/Cargo.toml \
    "$racine"/crates/*/Cargo.toml 2>/dev/null | head -n 1)
if [ -n "$evenement" ]; then
    while IFS= read -r -d '' cache; do
        find "$cache" -mindepth 1 -maxdepth 1 ! -newer "$evenement" -exec rm -rf -- {} +
    done < <(find "$racine/target" -maxdepth 4 -type d -name incremental -print0 2>/dev/null)
fi
# **Le disque plein avant la commande, pas pendant** (🐞 196) : une suite qui tombe sur « No space
# left on device » tombe au hasard, ou passe à tort. Il faut au moins ce que la plus gourmande des
# commandes bornées a déjà pris au disque (sa pointe, retenue dans `target/.borne-disque`), plus
# de quoi récrire tout le dossier de Glucose — le Glucose installé écrit sur ce disque. Aucun nombre choisi :
# ce que nos commandes ont pris, et ce qu'il a.
# Pour dire quoi vider, pas seulement refuser : le plus gros `target` parmi les arbres dont tout le travail est déjà sur une
# autre branche, et sa dernière commande — un atelier vivant qu'on vient de fusionner s'y reconnaît.
le_plus_gros_fini() {
    local arbre tete branche ko gros=0 dit=
    while read -r arbre tete branche; do
        branche=${branche#[} branche=${branche%]}
        [ -d "$arbre/target" ] && [ "$arbre" != "$principal" ] && [ "$arbre" != "$racine" ] || continue
        [ -z "$(git -C "$arbre" status --porcelain 2>/dev/null)" ] || continue
        git -C "$racine" for-each-ref --contains "$tete" --format='%(refname:short)' refs/heads \
            | grep -qvxF -- "$branche" || continue
        ko=$(du -sk "$arbre/target" 2>/dev/null | cut -f1)
        [ "${ko:-0}" -gt "$gros" ] || continue
        gros=$ko
        dit="$arbre/target ($(( ko / 1048576 )) Go, $branche, dernière commande le $(
            date -r "$arbre/target/.borne-arbre" '+%d/%m à %H:%M' 2>/dev/null || echo '?'))"
    done < <(git -C "$racine" worktree list 2>/dev/null)
    [ -z "$dit" ] || echo "Le plus gros d'un travail déjà fusionné : $dit."
}
libre_ko() { df -Pk "$racine" | awk 'NR == 2 { print $4 }'; }
pointe="$racine/target/.borne-disque"
besoin_ko=$(cat "$pointe" 2>/dev/null || echo 0)
sien_ko=$(du -sk "$HOME/.local/state/glucose" 2>/dev/null | cut -f1)
libre_avant=$(libre_ko)
if [ "$libre_avant" -lt $(( besoin_ko + ${sien_ko:-0} )) ]; then
    echo "borne.sh : le disque n'a plus que $(( libre_avant / 1048576 )) Go libres ; il en faut" \
         "$(( (besoin_ko + ${sien_ko:-0}) / 1048576 + 1 )) (la plus gourmande des commandes bornées" \
         "en a pris $(( besoin_ko / 1048576 )), le Glucose installé en garde $(( ${sien_ko:-0} / 1024 )) Mo)." \
         "Rien n'est lancé : libérer target/ (fiche 426). $(le_plus_gros_fini)" >&2
    exit 75
fi
total_ko=$(awk '/MemTotal/ {print $2}' /proc/meminfo)
disponible_ko=$(awk '/MemAvailable/ {print $2}' /proc/meminfo)
une_compilation_ko=$(( 2560 * 1024 ))
borne_ko=$(( total_ko * 6 / 10 ))
laisse_ko=$(( disponible_ko - 1024 * 1024 ))
[ "$laisse_ko" -lt "$borne_ko" ] && borne_ko=$laisse_ko
# La moitié, même seule : la voisine peut arriver. Arrivée la seconde, elle prend la moitié de ce qui reste, et les deux ensemble
# ne promettent jamais plus que la machine n'a.
[ -n "${partage:-}" ] && borne_ko=$(( borne_ko / 2 ))
if [ "$borne_ko" -lt "$une_compilation_ko" ]; then
    echo "borne.sh : la machine ne laisse que $(( disponible_ko / 1024 )) Mo sans faire swapper ce qui" \
         "tourne déjà ; il en faut $(( (une_compilation_ko + 1024 * 1024) / 1024 )). Rien n'est lancé." >&2
    exit 75
fi
compilations=$(( borne_ko / une_compilation_ko ))
export CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-$compilations}
export RUST_TEST_THREADS=${RUST_TEST_THREADS:-$(( ($(nproc) + 1) / 2 ))}
echo "borne.sh : $(( borne_ko / 1024 )) Mo, $CARGO_BUILD_JOBS compilation(s) à la fois" >&2
# La pointe se lit pendant la commande, une fois par seconde : ce qu'elle écrit puis efface compte.
plus_bas=$(mktemp)
echo "$libre_avant" > "$plus_bas"
# De même sa mémoire, celle de ses programmes sans le cache des fichiers, que le noyau reprend quand il veut. La commande dit
# d'abord dans quelle part elle vit, puis devient elle-même : personne d'autre n'y reste.
part=$(mktemp)
memoire=$(mktemp)
echo 0 > "$memoire"
(
    while kill -0 $$ 2>/dev/null; do
        l=$(libre_ko)
        [ "$l" -lt "$(cat "$plus_bas")" ] && echo "$l" > "$plus_bas"
        m=$(awk '$1 == "anon" { print int($2 / 1048576) }' "/sys/fs/cgroup$(cat "$part")/memory.stat" 2>/dev/null)
        [ "${m:-0}" -gt "$(cat "$memoire")" ] && echo "$m" > "$memoire"
        sleep 1
    done
) 4>&- 5>&- 6>&- 9>&- &
veilleur=$!
systemd-run --user --scope --quiet -p MemoryMax="${borne_ko}K" -p MemorySwapMax=0 \
    nice -n 10 bash -c 'sed -n "s/^0:://p" /proc/self/cgroup > "$0"; exec "$@"' "$part" "$@" 4>&- 5>&- 6>&- 9>&-
code=$?
[ -n "${premiere:-}" ] && noter "$@"
[ -n "${premiere:-}" ] && [ "$code" -lt 128 ] && rm -f "$coupee"
kill "$veilleur" 2>/dev/null
pris_ko=$(( libre_avant - $(cat "$plus_bas") ))
rm -f "$plus_bas" "$part" "$memoire"
[ -d "$racine/target" ] && [ "$pris_ko" -gt "$besoin_ko" ] && echo "$pris_ko" > "$pointe"
exit "$code"
