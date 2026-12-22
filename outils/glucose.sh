#!/usr/bin/env bash
# `glucose` : lance TOUJOURS le Glucose compilé dans son dépôt, jamais une app installée
# (sa demande du 2026-11-22). Recompiler suffit : il n'y a pas d'étape de mise à jour.
#
#   glucose                    la fenêtre ; sa sortie va dans ~/sortie-glucose.txt
#   glucose doc.glucose        ouvre ce document (même chose)
#   glucose --toujours-ouvert  le service : attend, sans déranger, que Glucose ne soit plus ouvert
#   glucose aide | lire …      les commandes de la porte, dans le terminal
#   glucose --mcp              le relais MCP vers le Glucose ouvert (pour Claude Code)
#
# NixOS ne garde qu'un renvoi vers ce fichier (fiche 446) : le changer ne demande plus de
# reconstruire. Tout est dans une fonction, que bash lit entière avant de la lancer : le service
# peut y attendre des heures pendant qu'une session récrit ce fichier.
set -u

lancer() {
  depot="$HOME/Projets/GlucoseGit"
  programme="${GLUCOSE_EXE:-$depot/target/release/glucose-desktop}"
  sortie="$HOME/sortie-glucose.txt"
  # Le `nix develop` du dépôt, enregistré en profil : une racine que le ménage hebdomadaire de Nix
  # n'efface pas (le programme est lié à ses bibliothèques) ; la liste des bibliothèques ouvertes à
  # l'exécution ne vit qu'à un endroit, la recette du dépôt (nix/glucose.nix).
  profil="$HOME/.local/share/glucose-depot/environnement"

  if [ ! -x "$programme" ]; then
    echo "Glucose n'est pas encore compilé ($programme manque). Dans $depot :" >&2
    echo "  bash outils/borne.sh nix develop -c cargo build --release -p glucose-desktop --bin glucose-desktop" >&2
    exit 1
  fi

  # La recette a changé depuis le profil (stat sans -L : la date du lien, pas celle du store) : le refaire.
  for f in flake.nix flake.lock nix/glucose.nix; do
    if [ ! -e "$profil" ] || [ "$(stat -c %Y "$depot/$f")" -gt "$(stat -c %Y "$profil")" ]; then
      (cd "$depot" && nix develop --profile "$profil" -c true) >/dev/null 2>&1
      break
    fi
  done

  # Seulement les bibliothèques : `nix develop` changerait aussi TMPDIR (un dossier neuf à chaque
  # lancement : la chronique, les copies et le relais s'y perdraient) et ~80 variables de compilation.
  bibliotheques="$(nix develop "$profil" -c printenv LD_LIBRARY_PATH 2>/dev/null)"
  export LD_LIBRARY_PATH="$bibliotheques${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"

  case "${1:-}" in
    --toujours-ouvert)
      if [ $# -gt 1 ]; then
        echo "glucose --toujours-ouvert : rien d'autre à dire" >&2
        exit 2
      fi
      "$programme" --attendre-son-tour
      exec "$programme" >"$sortie" 2>&1
      ;;
    "" | *.glucose)
      # Déjà ouvert : sa fenêtre est prévenue, et son journal, où elle écrit, reste entier (🐞 210).
      if "$programme" --rendre-la-main "$@"; then exit 0; fi
      # La fenêtre. Il ne voit pas la console : la sortie va dans un fichier qu'on lit.
      echo "Glucose s'ouvre — sa sortie : ~/sortie-glucose.txt"
      exec "$programme" "$@" >"$sortie" 2>&1
      ;;
    *)
      exec "$programme" "$@"
      ;;
  esac
}

lancer "$@"
exit
