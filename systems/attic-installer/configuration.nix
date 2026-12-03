# The CakeOS Attic installer ISO: nixosConfigurations.cakeos-attic-installer.
#
# It is not a mode of the CakeOS installer (systems/installer). It carries the finished
# appliance system (systems/attic) in its store, so an install is disko + `nixos-install
# --system`: no evaluation, no download, minutes, and no network needed until the person
# has set one up. tty1 runs the setup app (setup.nix), which asks for the machine's values
# and writes them to /var/lib/cakeos-attic on the target.
#
# Built for the VM it installs: UEFI only (the appliance boots with systemd-boot), a
# virtio-gpu console at 1280x800 drawn on the CPU, DHCP on every Ethernet link.
{
    config,
    lib,
    pkgs,
    modulesPath,
    inputs,
    ...
}:
{
    imports = [
        inputs.disko.nixosModules.disko
        "${modulesPath}/installer/cd-dvd/installation-cd-base.nix"
        # The haiiro boot menu and console (palette, font, prompt) the CakeOS ISO wears.
        ../installer/theme.nix
        ./setup.nix
    ];

    networking.hostName = "cakeos-attic-installer";
    nixpkgs.hostPlatform = lib.mkDefault "x86_64-linux";

    time.timeZone = "UTC";
    i18n.defaultLocale = "en_US.UTF-8";

    isoImage = {
        # The appliance, ready to install: its closure is in the ISO's store, registered in
        # the live system's Nix database, so nixos-install only copies it across.
        storeContents = [ config.cakeos.atticInstaller.system ];
        # UEFI only, like the appliance.
        makeBiosBootable = false;
        makeEfiBootable = true;
        volumeID = lib.mkOverride 40 "CAKEOS_ATTIC";
    };
    image.baseName = lib.mkOverride 40 "cakeos-attic-installer";

    # The Proxmox console is a VirtIO-GPU laid out for 1280x800; the serial console is the
    # way to reach a shell when a test harness drives the VM (as in systems/installer).
    boot.kernelParams = [
        "video=Virtual-1:1280x800"
        "console=ttyS0,115200"
        "console=tty0"
    ];
    hardware.graphics.enable = true;
    services.qemuGuest.enable = true;

    # The setup app tests the S3 endpoint and the Discord webhook, so the live system has
    # to get online by itself: DHCP on every Ethernet link, DNS from resolved.
    networking = {
        useNetworkd = true;
        useDHCP = false;
        networkmanager.enable = lib.mkForce false;
        wireless.enable = lib.mkForce false;
    };
    services.resolved.enable = true;
    systemd.network.networks."10-cakeos-attic-ethernet" = {
        matchConfig.Type = "ether";
        networkConfig.DHCP = "yes";
        # An address is enough for setup: don't hold boot for it.
        linkConfig.RequiredForOnline = "no";
    };
    # The installer ISO has no use for waiting on a network at boot.
    systemd.network.wait-online.enable = false;

    # The disk layout is built into the ISO as disko's own script (partition.sh runs it with
    # the chosen disk filled in for the placeholder). Running the disko CLI instead would
    # evaluate nixpkgs and build wrappers on the live system, which has no network and not the
    # compiler those builds need. disko's NixOS module is only used for that script: it must
    # not turn the layout into the live system's file systems.
    disko.enableConfig = false;
    disko.devices = (import ./disko-config.nix { disk = "/dev/@ATTIC_DISK@"; }).disko.devices;

    system.installer.channel.enable = lib.mkForce false;
    nix.settings = {
        experimental-features = [
            "nix-command"
            "flakes"
        ];
        trusted-users = [ "root" ];
    };

    # Where the appliance system sits, for anything on the console that wants it.
    environment.etc."cakeos-attic-installer/system".source = config.cakeos.atticInstaller.system;

    # What the setup app (and a person with a shell) calls. The Restore step runs litestream
    # against the bucket, and the Done step runs atticd from here against /mnt to make the
    # cache: attic-server and litestream are the same store paths the appliance uses.
    environment.systemPackages = with pkgs; [
        attic-server
        litestream
        sqlite
        openssl
        curl
        iproute2
        util-linux
        nixos-install-tools
        gptfdisk
        parted
        dosfstools
        e2fsprogs
        jq
    ];

    # tty1 autologs in as root and starts the setup app. Not `exec`ed: the app has to be able
    # to hand back a shell, and any abnormal exit leaves a sentinel so the next login does not
    # start it again by itself (`cake-install-attic` clears it).
    services.getty.autologinUser = lib.mkForce "root";
    users.users.root.shell = pkgs.bash;
    programs.bash.loginShellInit = ''
        if [[ "$(tty)" == "/dev/tty1" ]]; then
            if [[ -e /run/cakeos-attic-installer-stopped ]]; then
                echo
                echo "The installer is not running. Start it with:  cake-install-attic"
                echo
            else
                cake-install-attic || true
            fi
        fi
    '';

    system.nixos.distroName = "CakeOS Attic Installer";
    system.nixos.distroId = "cakeos-attic";
    system.stateVersion = "26.05";
}
