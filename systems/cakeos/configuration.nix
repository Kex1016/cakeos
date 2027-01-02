{
  pkgs,
  lib,
  config,
  genName,
  ...
}:

let
  cakeosCache = lib.importJSON ../../modules/cakeos/cakeos-cache.json;
  xinuxNeeded =
    config.cakeos.kernel == "cachyos"
    && !(cakeosCache.publicKey != null && cakeosCache.servesCachyosKernel);
in
{
  imports = [
    # Per-machine identity and install-time choices, written by the installer.
    ../../gen/${genName}-hardware.nix
    ../../gen/${genName}.nix

    ../../modules/desktops
    ../../modules/system/core/locale.nix
    ../../modules/system/core/volume-fix.nix
    ../../modules/system/core/boot.nix
    ../../modules/system/core/branding.nix
    ../../modules/system/core/grub.nix
    ../../modules/system/core/vm-guest.nix
    ../../modules/system/core/fonts.nix
    ../../modules/system/apps/gaming.nix
    ../../modules/system/apps/steam.nix
    ../../modules/system/apps/ntsync.nix
    ../../modules/system/apps/vpn.nix
    ../../modules/system/apps/librepods.nix
    ../../modules/system/apps/tablet.nix
    ../../modules/system/apps/tailscale.nix
  ]
  # `cakeos-wm` picks the desktop here, over gen/<genName>.nix's own choice, so
  # it never has to edit the installer's file (whatever version wrote it).
  ++ lib.optional (builtins.pathExists ../../gen/overrides/desktop.nix) ../../gen/overrides/desktop.nix;

  # The account name comes from the installer, so the home-manager user is
  # wired up here rather than in flake.nix, where `config` is not in scope.
  home-manager.users.${config.cakeos.primaryUser} = import ./home.nix;

  # Kernel choice comes from the installer. Set explicitly for every value —
  # leaving it to NixOS's own default would silently give the LTS series.
  boot.kernelPackages =
    {
      latest = pkgs.linuxPackages_latest;
      cachyos = pkgs.cachyosKernels.linuxPackages-cachyos-latest;
      cachyos-v3 = pkgs.cachyosKernels.linuxPackages-cachyos-latest-x86_64-v3;
      lts = pkgs.linuxPackages;
    }
    .${config.cakeos.kernel};

  # The only thing this cache serves is the CachyOS kernel, and it is slow
  # enough that merely having it configured costs real time on every narinfo
  # query. Pull it in only when that kernel was actually chosen, and only until
  # CakeOS's own cache serves it (servesCachyosKernel in
  # modules/cakeos/cakeos-cache.json): CI pushes the kernel there, so machines
  # no longer need this mirror. It has no x86-64-v3 kernel, so `cachyos-v3`
  # never asks it: that one only comes from CakeOS's cache
  # (.github/cache/kernel.sh).
  nix.settings.extra-substituters = lib.mkIf xinuxNeeded [
    "https://cache.xinux.uz"
  ];
  nix.settings.extra-trusted-public-keys = lib.mkIf xinuxNeeded [
    "cache.xinux.uz:BXCrtqejFjWzWEB9YuGB7X2MV4ttBur1N8BkwQRdH+0="
  ];

  programs.appimage = {
    enable = true;
    binfmt = true;
  };

  # Only for `system.build.vm` (build-vm.sh), never a real install. Sized here
  # rather than with QEMU's -m: the virtiofs-shared store needs its memory
  # backend to match the machine size.
  virtualisation.vmVariant.virtualisation = {
    memorySize = 8192;
    cores = 4;
  };

  system.nixos.distroName = "CakeOS";
  system.nixos.distroId = "cakeos";
  system.stateVersion = "26.05";
}