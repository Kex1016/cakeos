# A guest set up like the Attic VM on Proxmox: q35, OVMF, 4 vCPUs, 3 GiB, a VirtIO SCSI disk,
# VirtIO-GPU 2D at 1280x800 with no VirGL, so Mesa's lavapipe is the only Vulkan device. cage
# (pixman) runs harness/bench.sh as its client; the results land in $SPIKE_OUT on the host.
{ pkgs, lib, modulesPath, spikes, ... }:
let
  bench = pkgs.writeShellApplication {
    name = "spike-bench";
    runtimeInputs = with pkgs; [ coreutils gnugrep gawk procps sysstat wtype grim python3 util-linux wlr-randr ];
    text = builtins.readFile ../harness/bench.sh;
  };
in
{
  imports = [ "${modulesPath}/virtualisation/qemu-vm.nix" ];

  system.stateVersion = "26.05";
  networking.hostName = "attic-spike";

  virtualisation = {
    cores = 4;
    memorySize = 3072;
    graphics = false; # -nographic: serial on stdio; the virtio-gpu below still exists
    useNixStoreImage = true; # the closure on a disk, not 9p from the host
    writableStore = false;
    qemu.diskInterface = "scsi";
    qemu.options = [
      "-machine q35"
      "-bios ${pkgs.OVMF.fd}/FV/OVMF.fd"
      "-vga none"
      "-device virtio-gpu-pci,xres=1280,yres=800"
      "-qmp unix:\${SPIKE_QMP:-/tmp/spike-qmp.sock},server=on,wait=off"
    ];
    sharedDirectories.out = {
      source = "\${SPIKE_OUT:-/tmp/spike-out}";
      target = "/out";
      writable = true;
    };
  };

  boot.kernelParams = [ "video=Virtual-1:1280x800" ];
  hardware.graphics.enable = true;
  fonts.packages = [ pkgs.dejavu_fonts ];

  users.users.spike = {
    isNormalUser = true;
    extraGroups = [ "wheel" "video" "input" ];
  };
  security.sudo.wheelNeedsPassword = false;

  services.cage = {
    enable = true;
    user = "spike";
    program = lib.getExe bench;
    environment = {
      WLR_RENDERER = "pixman";
      WLR_NO_HARDWARE_CURSORS = "1";
      VK_ICD_FILENAMES = "/run/opengl-driver/share/vulkan/icd.d/lvp_icd.x86_64.json";
      SPIKE_BINS = "zed=${lib.getExe spikes.zed} ce=${lib.getExe spikes.ce}";
      SPIKE_RESULTS = "/out";
      SPIKE_POWEROFF = "1";
      # Generous: without KVM every step runs under TCG emulation.
      SPIKE_WAIT_S = "1200";
      SPIKE_SETTLE_S = "5";
    };
  };
  systemd.services."cage-tty1".after = [ "systemd-udev-settle.service" ];
}
