# One spike binary: flavour "zed" (Zed's gpui from git) or "ce" (gpui-ce from crates.io).
{
  lib,
  rustPlatform,
  pkg-config,
  makeWrapper,
  wayland,
  libxkbcommon,
  vulkan-loader,
  fontconfig,
  freetype,
  libxcb,
  flavour,
}:
let
  # gpui-ce 0.3.0 links libxcb and libxkbcommon-x11 even when only its wayland feature is on.
  runtimeLibs = [ wayland libxkbcommon vulkan-loader fontconfig freetype ] ++ lib.optional (flavour == "ce") libxcb;
in
rustPlatform.buildRustPackage {
  pname = "spike-${flavour}";
  version = "0.1.0";
  src = lib.fileset.toSource {
    root = ../..;
    fileset = lib.fileset.unions [
      ./common
      ./${flavour}
      ../../theme/haiiro.nix
    ];
  };
  sourceRoot = "source/appliance/spike/${flavour}";
  cargoLock = {
    lockFile = ./${flavour}/Cargo.lock;
    # Git dependencies of Zed's gpui; gpui-ce needs none.
    outputHashes = import ./${flavour}/git-hashes.nix;
  };
  nativeBuildInputs = [ pkg-config makeWrapper ];
  buildInputs = runtimeLibs;
  doCheck = false;
  postFixup = ''
    wrapProgram $out/bin/spike-${flavour} --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath runtimeLibs}
  '';
  meta.mainProgram = "spike-${flavour}";
}
