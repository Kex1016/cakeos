{
  lib,
  callPackage,
  writeShellApplication,
  wakeonlan,
  tailscale,
  openssh,
  iproute2,
  gawk,
  coreutils,
}:
writeShellApplication {
  name = "wake-mainframe";
  runtimeInputs = [
    wakeonlan
    tailscale
    openssh
    iproute2
    gawk
    coreutils
  ];
  text = builtins.readFile ./wake-mainframe.sh;
  passthru.tests.script = callPackage ./tests { };
  meta = {
    description = "Wake the main PC with a magic packet and optionally enter remote mode";
    platforms = lib.platforms.linux;
    mainProgram = "wake-mainframe";
  };
}
