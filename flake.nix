{
  description = "bl1z - table and note app with formulas";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forEach = f: nixpkgs.lib.genAttrs systems (system:
        f (import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default ]; }));
    in
    {
      packages = forEach (pkgs:
        let
          toolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
          rustPlatform = pkgs.makeRustPlatform { cargo = toolchain; rustc = toolchain; };
          # GPUI โหลดไลบรารีเหล่านี้ตอนรัน
          runtime = with pkgs; [
            fontconfig
            freetype
            libxkbcommon
            wayland
            vulkan-loader
            libGL
            libx11
            libxcb
            libxcursor
            libxrandr
            libxi
            alsa-lib
            openssl
          ];
        in
        {
          default = rustPlatform.buildRustPackage {
            pname = "bl1z";
            version = "0.1.0-alpha.1";
            src = self;
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "bl1z-app" "--features" "desktop" "--bin" "bl1z" ];
            doCheck = false;
            nativeBuildInputs = with pkgs; [ pkg-config cmake makeWrapper rustPlatform.bindgenHook ];
            buildInputs = runtime;
            postInstall = ''
              wrapProgram $out/bin/bl1z \
                --prefix LD_LIBRARY_PATH : ${pkgs.lib.makeLibraryPath runtime}
            '';
            meta.mainProgram = "bl1z";
          };
        });
    };
}
