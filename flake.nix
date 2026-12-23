{
  description = "Stoelendans — move and roll back contest teams, for GEHACK";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      flake-utils,
      rust-overlay,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        lib = pkgs.lib;
        # dx needs the wasm target in the toolchain's sysroot, which nixpkgs' rustc lacks.
        toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        rustPlatform = pkgs.makeRustPlatform {
          cargo = toolchain;
          rustc = toolchain;
        };

        # dx and wasm-bindgen must match dioxus 0.7.10 and wasm-bindgen 0.2.130 in Cargo.lock exactly; nixpkgs has dioxus-cli 0.7.9 and wasm-bindgen-cli 0.2.121.
        wasm-bindgen-cli = pkgs.buildWasmBindgenCli rec {
          src = pkgs.fetchCrate {
            pname = "wasm-bindgen-cli";
            version = "0.2.130";
            hash = "sha256-9Og1O/6/VC3sc5hBjoIWBErmLW2UHGMsTQO+6+m/dng=";
          };
          cargoDeps = pkgs.rustPlatform.fetchCargoVendor {
            inherit src;
            inherit (src) pname version;
            hash = "sha256-j81sUf1m5yXU4FJfGj7GV+hdqVCV8mRmNb0QIsMCjqw=";
          };
        };
        dioxus-cli = pkgs.dioxus-cli.overrideAttrs (old: rec {
          version = "0.7.10";
          src = pkgs.fetchCrate {
            pname = "dioxus-cli";
            inherit version;
            hash = "sha256-kPzo5zRSVs46SjiDRKpKxca8kPcWUgqc/LMKQsk0sC8=";
          };
          cargoDeps = pkgs.rustPlatform.fetchCargoVendor {
            inherit src;
            pname = "dioxus-cli";
            inherit version;
            hash = "sha256-cvBVIkIqBjXFifYNpL2DqZpQcBaX/59Xw0ZJKUvUcIs=";
          };
          doCheck = false;
        });

        stoelendans = rustPlatform.buildRustPackage {
          pname = "stoelendans";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [
            dioxus-cli
            wasm-bindgen-cli
            pkgs.binaryen
            pkgs.makeWrapper
          ]
          # dx re-signs the server binary on macOS after embedding the assets.
          ++ lib.optional pkgs.stdenv.hostPlatform.isDarwin pkgs.darwin.sigtool;
          # dx takes wasm-bindgen, wasm-opt and esbuild from PATH instead of downloading them.
          env.NO_DOWNLOADS = "1";
          buildPhase = ''
            runHook preBuild
            export HOME=$TMPDIR
            (cd crates/app && dx bundle --web --release --out-dir "$TMPDIR/bundle")
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            mkdir -p $out/share $out/bin
            cp -r "$TMPDIR/bundle" $out/share/stoelendans
            # The server serves the `public` directory next to its binary.
            makeWrapper $out/share/stoelendans/server $out/bin/stoelendans
            runHook postInstall
          '';
          # `cargo test --workspace` runs them; dx builds no test binaries.
          doCheck = false;
          meta.mainProgram = "stoelendans";
        };
      in
      {
        packages.default = stoelendans;

        devShells.default = pkgs.mkShell {
          packages = [ pkgs.rustup ];
        };
      }
    );
}
