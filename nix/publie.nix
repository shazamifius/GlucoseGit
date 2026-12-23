# Le Glucose publié, pris tout fait (fiche 530) : le `.deb` de la version que nomme `publie.json`, posé dans Nix.
#
# Rien ne se compile. `publie.json` porte son empreinte, écrite après chaque publication par
# `outils/publication/nix.py`, une fois la signature du fichier vérifiée : Nix refuse tout autre fichier.
# `recette` : le paquet qui compile (`glucose.nix`), d'où viennent la liste des bibliothèques et les greffons.
{
  lib,
  stdenv,
  fetchurl,
  dpkg,
  autoPatchelfHook,
  makeWrapper,
  recette,
  publie,
}:

stdenv.mkDerivation {
  pname = "glucose";
  inherit (publie) version;

  src = fetchurl {
    url = "https://github.com/shazamifius/GlucoseGit/releases/download/v${publie.version}/Glucose_${publie.version}_amd64.deb";
    inherit (publie) hash;
  };

  nativeBuildInputs = [
    dpkg
    autoPatchelfHook
    makeWrapper
  ];
  buildInputs = [ stdenv.cc.cc.lib ];
  # Ce que Glucose ouvre pendant l'exécution, sans le déclarer : la même liste que le paquet compilé.
  # `getLib` : GStreamer range ses bibliothèques à part de ses commandes.
  runtimeDependencies = map lib.getLib recette.passthru.ouvertes;

  unpackPhase = "dpkg-deb -x $src .";
  dontConfigure = true;
  dontBuild = true;
  # Le programme publié part tel quel, à ses chemins de bibliothèques près.
  dontStrip = true;

  # Les greffons des vidéos : le programme compilé par Nix les porte en lui, celui-ci les reçoit au lancement.
  installPhase = ''
    runHook preInstall
    mkdir -p $out/bin
    cp usr/bin/glucose $out/bin/glucose-desktop
    cp -r usr/share $out/share
    runHook postInstall
  '';
  postFixup = ''
    makeWrapper $out/bin/glucose-desktop $out/bin/glucose \
      --prefix GST_PLUGIN_PATH_1_0 : ${recette.passthru.cheminDesGreffons}
  '';

  inherit (recette) meta;
}
