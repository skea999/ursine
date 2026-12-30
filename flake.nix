{
  description = "Ursine — FeralOS control center (ursined daemon + GUI)";

  # Stable nixpkgs: only used for packaging (no musl toolchain build).
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";

  outputs = {nixpkgs, ...}: let
    system = "x86_64-linux";
    pkgs = nixpkgs.legacyPackages.${system};
    bin = import ./nix/binary.nix;

    # Package dependency chain:
    #   ursine (GUI) -> ursined (daemon) -> ursine-activate (system tools)
    # The GUI does not need the activation tools directly; installing it pulls
    # the daemon, and installing the daemon pulls the tools it uses.
    activateTool = pkgs.runCommand "ursine-activate-${bin.version}" {} ''
      mkdir -p $out/bin
      cp ${./src/tools/ursine-activate.sh} $out/bin/ursine-activate
      cp ${./src/tools/ursine-deactivate.sh} $out/bin/ursine-deactivate
      chmod 0755 $out/bin/ursine-activate $out/bin/ursine-deactivate
    '';

    # Internal unpacked release. The pinned tarball contains the three
    # binaries, packaging assets, install.sh and the activation scripts.
    release = pkgs.stdenvNoCC.mkDerivation {
      pname = "ursine-release";
      inherit (bin) version;

      src = pkgs.fetchurl {
        inherit (bin) url sha256;
      };

      nativeBuildInputs = [pkgs.gnutar];
      dontUnpack = true;
      installPhase = ''
        mkdir -p $out
        tar xzf $src -C $out
      '';
    };

    # Root-side binaries: the daemon plus the root CLI (ursinectl), which
    # shares the daemon package so every Ursine install carries it.
    daemonCore = pkgs.runCommand "ursined-core-${bin.version}" {} ''
      mkdir -p $out/bin $out/packaging
      install -Dm0755 ${release}/bin/ursined $out/bin/ursined
      install -Dm0755 ${release}/bin/ursinectl $out/bin/ursinectl
      cp -R ${release}/packaging/. $out/packaging/
    '';

    # The GUI package carries its desktop entry and icon so any profile
    # install shows up in the launcher (XDG_DATA_DIRS includes the profile).
    guiCore = pkgs.runCommand "ursine-core-${bin.version}" {} ''
      install -Dm0755 ${release}/bin/ursine $out/bin/ursine
      install -Dm0644 ${release}/packaging/org.feralos.Ursine.desktop \
        $out/share/applications/org.feralos.Ursine.desktop
      install -Dm0644 ${release}/packaging/icons/org.feralos.Ursine.svg \
        $out/share/icons/hicolor/scalable/apps/org.feralos.Ursine.svg
      install -Dm0644 ${./LICENSE} $out/share/licenses/ursine/LICENSE
      install -Dm0644 ${./THIRD-PARTY-NOTICES.md} \
        $out/share/licenses/ursine/THIRD-PARTY-NOTICES.md
      install -Dm0644 ${./LICENSES/GPL-3.0-or-later.txt} \
        $out/share/licenses/ursine/LICENSES/GPL-3.0-or-later.txt
    '';

    # The daemon owns system activation; therefore its package carries the
    # activation/deactivation tools and the packaging assets.
    ursined = pkgs.symlinkJoin {
      pname = "ursined";
      inherit (bin) version;
      paths = [daemonCore activateTool];

      meta = {
        description = "Ursine root daemon with system activation tools (musl)";
        license = pkgs.lib.licenses.isc;
        mainProgram = "ursined";
        platforms = ["x86_64-linux"];
      };
    };

    # The desktop package depends on the daemon package, so installing the
    # GUI is sufficient for a complete Ursine installation.
    ursine = pkgs.symlinkJoin {
      pname = "ursine";
      inherit (bin) version;
      paths = [guiCore ursined];

      meta = {
        description = "Ursine control center: ursined daemon + ursine GUI (musl)";
        # GUI binary links GPL-3.0-or-later iced-headerbar/iced-gtk-theme;
        # daemon and CLI source remain ISC.
        license = [
          pkgs.lib.licenses.isc
          pkgs.lib.licenses.gpl3Plus
        ];
        mainProgram = "ursined";
        platforms = ["x86_64-linux"];
      };
    };
  in {
    packages.${system} = {
      default = ursine;
      inherit ursine ursined;
      "ursine-activate" = activateTool;
    };

    apps.${system} = {
      activate = {
        type = "app";
        program = "${activateTool}/bin/ursine-activate";
      };
      deactivate = {
        type = "app";
        program = "${activateTool}/bin/ursine-deactivate";
      };
    };

    # `nix build --out-link artifacts/result` → artifacts/result/bin/{ursined,ursine}
    checks.${system} = {
      package = ursine;
      daemon = ursined;
      activation = activateTool;
    };
  };
}
