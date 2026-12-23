{
  description = "Glucose — la toile infinie des idées et des images, en Rust natif";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      systemes = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      # De quel code vient ce paquet (🐞 257) : le jour et l'empreinte, que Nix connaît, et la dernière version
      # publiée, que nomment les notes de la suivante (« Ce qui change depuis la … », vérifié à la publication).
      origine =
        let
          jour = self.lastModifiedDate or "";
          morceau = builtins.substring;
          date = "${morceau 6 2 jour}/${morceau 4 2 jour}/${morceau 0 4 jour}";
          empreinte = self.shortRev or self.dirtyShortRev or "";
          suite = nixpkgs.lib.splitString "change depuis la " (builtins.readFile ./outils/publication/notes.md);
          publiee = builtins.head (nixpkgs.lib.splitString "*" (builtins.elemAt suite 1));
          connue = builtins.length suite > 1 && builtins.match "[0-9][0-9A-Za-z.-]{0,40}" publiee != null;
        in
        "le code du ${date}"
        + nixpkgs.lib.optionalString (empreinte != "") " (${empreinte})"
        + nixpkgs.lib.optionalString connue ", plus neuf que la ${publiee}";
      pour = f: nixpkgs.lib.genAttrs systemes (system: f nixpkgs.legacyPackages.${system});
    in
    {
      # `nix run github:shazamifius/GlucoseGit` lance Glucose ; dans une configuration NixOS,
      # `inputs.glucose.packages.${system}.default` l'installe, et `nix flake update` le met à
      # jour — c'est ainsi que NixOS se met à jour (fiche 44 § 4).
      packages = pour (pkgs: rec {
        glucose = pkgs.callPackage ./nix/glucose.nix { inherit origine; };
        default = glucose;
      });

      # `nix develop` : de quoi construire et éprouver Glucose.
      devShells = pour (pkgs: let
        # Le programme seul, sans son origine : elle change à chaque commit.
        recette = pkgs.callPackage ./nix/glucose.nix { };
      in {
        default = pkgs.mkShell {
          inputsFrom = [ recette ];
          packages = with pkgs; [
            clippy
            rustfmt
          ];
          # Les bibliothèques ouvertes à l'exécution et les greffons des vidéos : ceux de la
          # recette (nix/glucose.nix), une seule liste.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath recette.passthru.ouvertes;
          GLUCOSE_GREFFONS_GST = recette.passthru.cheminDesGreffons;
          # Les épreuves ne passent pas par `main` : leurs greffons, GStreamer les lit d'ici (et
          # les garde dans son cache, fiche 169 § 4).
          GST_PLUGIN_PATH_1_0 = recette.passthru.cheminDesGreffons;
        };
      });
    };
}
