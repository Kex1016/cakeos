# The appliance's disk: one GPT disk, a 1 GiB ESP and the rest as root.
#
# systems/attic/configuration.nix mounts both by label, so the labels here are part of the
# appliance's contract: ESP "ATTIC-ESP" (vfat) on /boot, root "attic-root" (ext4) on /.
# No swap partition (the appliance uses zram) and no BIOS boot partition (systemd-boot,
# so UEFI only).
#
# Called by cakeos-attic-partition with:  --argstr disk /dev/vda
{ disk, ... }:
{
    disko.devices.disk.main = {
        device = disk;
        type = "disk";
        content = {
            type = "gpt";
            partitions = {
                ESP = {
                    size = "1G";
                    type = "EF00";
                    content = {
                        type = "filesystem";
                        format = "vfat";
                        mountpoint = "/boot";
                        mountOptions = [
                            "fmask=0077"
                            "dmask=0077"
                        ];
                        extraArgs = [
                            "-n"
                            "ATTIC-ESP"
                        ];
                    };
                };

                root = {
                    size = "100%";
                    content = {
                        type = "filesystem";
                        format = "ext4";
                        mountpoint = "/";
                        mountOptions = [ "noatime" ];
                        extraArgs = [
                            "-L"
                            "attic-root"
                        ];
                    };
                };
            };
        };
    };
}
