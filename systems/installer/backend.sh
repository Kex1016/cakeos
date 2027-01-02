#!/usr/bin/env bash
# What the CakeOS installers share: probing the machine, and the install itself
# (disko, the flake copy, gen/<config>.nix, nixos-install). install-tui.sh and
# the graphical installer only ask the questions.
#
#   cake-install-backend probe                 machine facts as JSON
#   cake-install-backend online                succeeds when the internet is there
#   cake-install-backend disks                 disks to install on, as JSON
#   cake-install-backend desktops              desktops and their blurbs, as JSON
#   cake-install-backend ram-gb                RAM in GiB
#   cake-install-backend swap-default          the swap size to offer
#   cake-install-backend check ANSWERS.json    is every answer one the system takes
#   cake-install-backend timezones             one zone per line
#   cake-install-backend mainframe USER DISK   a data disk to offer USER, if any
#   cake-install-backend kernel USER DISK      the kernel made for this PC, if it is the one
#   cake-install-backend wifi-scan             one SSID per line
#   cake-install-backend wifi-connect SSID     password on stdin
#   cake-install-backend install ANSWERS.json  erase, install, report progress
set -euo pipefail

LOG_FILE="${LOG_FILE:-/var/log/cake-installer.log}"
FLAKE_URL="${FLAKE_URL:-/etc/cakeos}"
TARGET_ROOT="${TARGET_ROOT:-/mnt}"
CRASH_FILE="cakeos-install-crash.log"

mkdir -p "$(dirname "$LOG_FILE")"
log() { echo "[$(date '+%T')] $*" >> "$LOG_FILE"; }

ram_gb() {
    local kb
    kb=$(awk '/MemTotal/ { print $2 }' /proc/meminfo)
    # MemTotal sits a little under the nominal size (firmware reservations), so
    # round rather than truncate: an 8 GiB machine must not read as 7.
    local gb=$(( (kb / 1024 + 512) / 1024 ))
    (( gb < 1 )) && gb=1
    echo "$gb"
}

swap_default() {
    local gb="$1"
    if (( gb <= 8 )); then
        echo "$(( gb * 2 ))G"
    elif (( gb <= 16 )); then
        echo "$(( gb + 8 ))G"
    else
        echo "24G"
    fi
}

# ICMP is often filtered (and never passes QEMU's user networking), so also try
# the binary cache itself.
online() {
    ping -q -c 1 -W 3 1.1.1.1 >/dev/null 2>&1 \
        || timeout 5 bash -c '</dev/tcp/cache.nixos.org/443' 2>/dev/null
}

wifi_device() { iw dev 2>/dev/null | awk '$1=="Interface"{print $2}' | head -n 1; }

# Non-USB disks of at least 50G, so the installer stick is never offered.
disks_json() {
    local path size model bytes
    while read -r path size model; do
        [ -n "$path" ] || continue
        if udevadm info --query=property --name="$path" 2>/dev/null | grep -q 'ID_BUS=usb'; then
            continue
        fi
        bytes=$(lsblk -bdno SIZE "$path" 2>/dev/null || echo 0)
        (( bytes >= 50 * 1000 * 1000 * 1000 )) || continue
        jq -n --arg path "$path" --arg size "$size" --arg model "${model:-unknown model}" \
            '{ path: $path, size: $size, model: $model }'
    done < <(lsblk -dpno NAME,SIZE,MODEL | grep -Ev 'loop|/dev/sr|/dev/fd') | jq -s .
}

desktops_json() {
    local d desc
    # list.nix is plain builtins, so it evaluates offline and without fetching
    # any flake input (the ISO has no network until the user connects).
    nix eval --json --file "$FLAKE_URL/modules/desktops/list.nix" 2>/dev/null | jq -r '.[]' | while read -r d; do
        desc=$(nix eval --raw --impure \
            --expr "(import $FLAKE_URL/modules/desktops/$d/meta.nix).description" 2>/dev/null) || desc=""
        jq -n --arg name "$d" --arg description "$desc" '{ name: $name, description: $description }'
    done | jq -s .
}

cmd_probe() {
    local gb
    gb=$(ram_gb)
    jq -n \
        --argjson online "$(online && echo true || echo false)" \
        --argjson wifi "$([ -n "$(wifi_device)" ] && echo true || echo false)" \
        --argjson ramGb "$gb" \
        --arg swapDefault "$(swap_default "$gb")" \
        --argjson disks "$(disks_json)" \
        --argjson desktops "$(desktops_json)" \
        '{ $online, $wifi, $ramGb, $swapDefault, $disks, $desktops }'
}

cmd_timezones() {
    timedatectl list-timezones 2>/dev/null && return 0
    find /etc/zoneinfo /usr/share/zoneinfo -type f -printf '%P\n' 2>/dev/null \
        | grep -E '^[A-Z][A-Za-z_]+/' | sort -u || true
}

# A second disk carrying MAINFRAME_LABEL, offered only to MAINFRAME_USER and
# never the disk about to be erased.
cmd_mainframe() {
    local user="$1" disk="$2"
    [ "$user" = "${MAINFRAME_USER:-majo}" ] || return 0
    lsblk -pno NAME,LABEL 2>/dev/null \
        | awk -v l="${MAINFRAME_LABEL:-Large}" '$2 == l { print $1 }' \
        | grep -v "^${disk}" | head -n1 || true
}

# The kernel picked for the PC in mainframe-pc.json, or nothing. Board and
# processor are model names that other people's machines share, so they only
# count together with the account and the data disk above. Whatever can't be
# read doesn't match.
cmd_kernel() {
    local pc="$FLAKE_URL/modules/cakeos/mainframe-pc.json" board cpu
    [ -n "$(cmd_mainframe "$1" "$2")" ] || return 0
    board=$(cat "${DMI_DIR:-/sys/class/dmi/id}/board_name" 2>/dev/null || true)
    cpu=$(awk -F '[ \t]*:[ \t]*' '
        $1 == "cpu family" && f == "" { f = $2 }
        $1 == "model" && m == "" { m = $2 }
        END { print f "/" m }' "${CPUINFO:-/proc/cpuinfo}" 2>/dev/null || true)
    jq -r --arg board "$board" --arg cpu "$cpu" '
        select(.board == $board and "\(.cpuFamily)/\(.cpuModel)" == $cpu) | .kernel // empty' "$pc" 2>/dev/null \
        || log "kernel: could not read $pc"
}

cmd_wifi_scan() {
    if command -v nmcli >/dev/null; then
        nmcli --terse --fields SSID device wifi list --rescan yes 2>/dev/null | grep -v '^$' | sort -u
        return 0
    fi
    local device
    device=$(wifi_device)
    [ -n "$device" ] || return 1
    ip link set "$device" up || true
    iwlist "$device" scan 2>/dev/null | awk -F '"' '/SSID/ && $2 != "" { print $2 }' | sort -u
}

cmd_wifi_connect() {
    local ssid="$1" pass device
    IFS= read -r pass || true
    # The ISO runs NetworkManager, which a hand-started wpa_supplicant fights.
    if command -v nmcli >/dev/null; then
        nmcli device wifi connect "$ssid" password "$pass" >> "$LOG_FILE" 2>&1 \
            || { echo "Could not connect to $ssid." >&2; return 1; }
        for _ in $(seq 1 15); do
            online && return 0
            sleep 1
        done
        echo "Connected to $ssid, but there is no internet." >&2
        return 1
    fi
    device=$(wifi_device)
    [ -n "$device" ] || { echo "No WiFi adapter found." >&2; return 1; }
    wpa_passphrase "$ssid" "$pass" > /etc/wpa_supplicant.conf
    wpa_supplicant -B -i "$device" -c /etc/wpa_supplicant.conf >> "$LOG_FILE" 2>&1 || true
    for _ in $(seq 1 15); do
        online && return 0
        sleep 1
    done
    echo "Could not connect to $ssid." >&2
    return 1
}

# ── Install ──────────────────────────────────────────────────

# The log wants plain text: carriage-return redraws become lines and ANSI codes
# go. Lines that are only a progress counter are dropped from the log but kept
# for a reader that is not a terminal, which uses them as its status line.
strip_ansi() {
    sed -u \
        -e 's/\r/\n/g' \
        -e 's/\x1b\[[0-9;?]*[a-zA-Z]//g' \
        -e 's/\x1b\][^\x07]*\x07//g' \
        | grep --line-buffered -vE '^[[:space:]]*$'
}
strip_progress() { strip_ansi | grep --line-buffered -vE '^\[[0-9][^]]*\][[:space:]]*$'; }

# Nix only draws its progress bar on a terminal, so `script` hands the step a
# pseudo-terminal either way. A terminal reader gets it as is; anything else
# (the graphical installer) gets plain lines.
run_step() {
    local status cmd
    printf -v cmd '%q ' "$@"
    if [ -t 1 ]; then
        script -qefc "$cmd" /dev/null 2>&1 | tee >(strip_progress >> "$LOG_FILE")
    else
        script -qefc "$cmd" /dev/null 2>&1 | strip_ansi | tee >(grep --line-buffered -vE '^\[[0-9][^]]*\][[:space:]]*$' >> "$LOG_FILE")
    fi
    status=${PIPESTATUS[0]}
    log "step '$1' exited $status"
    return "$status"
}

# A terminal gets a readable line (indented to match install-tui.sh), anything
# else a marker it can parse.
stage() {
    log "$2"
    if [ -t 1 ]; then
        printf '%s%s...\n' "${CAKE_INDENT:-}" "$2"
    else
        printf '::stage %s %s\n' "$1" "$2"
    fi
}

# The disk's stable /dev/disk/by-id name, for GRUB's BIOS install (sdX names
# can move between boots). Virtual disks often have none; then the plain path.
disk_by_id() {
    local link target
    target=$(readlink -f "$1")
    for link in /dev/disk/by-id/*; do
        case "$link" in *-part[0-9]*|*/wwn-*|*/nvme-eui.*) continue ;; esac
        if [ "$(readlink -f "$link")" = "$target" ]; then
            echo "$link"
            return
        fi
    done
    echo "$1"
}

# The hypervisor this runs under, as `cakeos.virtualMachine` spells it.
virtual_machine() {
    case "$(systemd-detect-virt --vm 2>/dev/null || true)" in
        vmware) echo vmware ;;
        qemu | kvm) echo qemu ;;
        *) echo none ;;
    esac
}

nix_list() {
    local out="" item
    for item in "$@"; do out+="\"$item\" "; done
    printf '[ %s]' "$out"
}

fail() {
    local report
    report="$(dirname "$LOG_FILE")/$CRASH_FILE"
    log "FATAL: $1"
    {
        echo "CakeOS installer crash report"
        echo "date: $(date -Is)"
        echo "error: $1"
        echo
        echo "--- answers ---"
        jq 'del(.userPassword, .rootPassword)' <<< "$ANSWERS" 2>/dev/null
        echo
        echo "--- last 400 log lines ---"
        tail -n 400 "$LOG_FILE" 2>/dev/null
    } > "$report" 2>&1
    if mountpoint -q "$TARGET_ROOT" 2>/dev/null \
        && mkdir -p "$TARGET_ROOT/var/log" && cp "$report" "$TARGET_ROOT/var/log/$CRASH_FILE" 2>/dev/null; then
        sync || true
        report="$TARGET_ROOT/var/log/$CRASH_FILE"
    fi
    if [ ! -t 1 ]; then
        printf '::crash %s\n' "$report"
        printf '::error %s\n' "$1"
    fi
    exit 1
}

# What cakeos.* takes, read from the module that declares it, so there is no
# second list to keep. The stand-in for `lib` is enough for that one file and
# needs no nixpkgs, so this works on the ISO without a network.
allowed_values() {
    nix eval --json --impure --expr "
        let
          lib = {
            mkOption = o: o;
            types = { enum = v: { values = v; }; listOf = t: t; str = null; bool = null; };
          };
          o = (import $FLAKE_URL/modules/cakeos/install-options.nix { inherit lib; }).options.cakeos;
        in
        { kernel = o.kernel.type.values; groups = o.groups.type.values; hardware = o.hardware.type.values; }"
}

# Names that are a system account's (NixOS refuses a second kind of user under
# them) or a Nix keyword (gen/<config>.nix writes the name bare). The graphical
# installer keeps the same list in gui/src/model.rs.
TAKEN_NAMES='\A(root|nobody|messagebus|sshd|daemon|avahi|colord|cups|flatpak|fwupd-refresh|gdm|gdm-greeter(-[0-9]+)?|geoclue|gnome-remote-desktop|greeter|nm-iodine|nm-openvpn|nscd|polkituser|rpc|rtkit|sddm|wpa_supplicant|systemd-.*|nixbld[0-9]*|if|then|else|assert|with|let|in|rec|inherit)\z'

# Everything in $ANSWERS ends up in gen/<config>.nix as written, and a value
# the system doesn't take would only show after the disk was erased.
check_answers() {
    local allowed desktops bad disk_bytes swap_bytes
    allowed=$(allowed_values) || fail "Could not read the installer's options from $FLAKE_URL."
    desktops=$(nix eval --json --file "$FLAKE_URL/modules/desktops/list.nix") \
        || fail "Could not read the desktop list from $FLAKE_URL."
    bad=$(jq -r --argjson ok "$allowed" --argjson desktops "$desktops" --arg taken "$TAKEN_NAMES" '
        def text($re): type == "string" and test($re);
        def one_of($list): . as $v | $list | index([$v]) != null;
        def each_of($list): type == "array" and all(.[]; one_of($list));
        [
          (select(.desktop | one_of($desktops) | not) | "desktop"),
          (select(.hostname | text("\\A[a-zA-Z0-9]([a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?\\z") | not) | "hostname"),
          (select(.username | text("\\A[a-z_][a-z0-9_-]{0,31}\\z") and (text($taken) | not) | not) | "username"),
          (select(.swapSize | text("\\A0{0,6}[1-9][0-9]{0,6}[GM]\\z") | not) | "swap size"),
          (select(.kernel // "latest" | one_of($ok.kernel) | not) | "kernel"),
          (select(.groups // [] | each_of($ok.groups) | not) | "package groups"),
          (select(.hardware // [] | each_of($ok.hardware) | not) | "hardware"),
          (select(.timeZone // "UTC" | text("\\A[A-Za-z0-9_+/-]+\\z") | not) | "time zone"),
          (select(.keyboardLayouts // ["us"]
                  | type != "array" or length == 0
                    or any(.[]; text("\\A[A-Za-z0-9_+-]+\\z") | not)) | "keyboard layouts"),
          (select(.autoLogin // false | type != "boolean") | "autologin"),
          (select([.mainframe.enable // false, .mainframe.linkSsh // false, .tmpfs.tmp // false, .tmpfs.etc // false]
                  | any(type != "boolean")) | "data disk or tmpfs choice"),
          (select(.mainframe.device // "" | text("\\A(/dev/[A-Za-z0-9/_.:+-]+)?\\z") | not) | "data disk"),
          (select(.mainframe.enable == true and (.mainframe.device // "") == "") | "data disk"),
          (select((.userPassword // "") == "" or (.rootPassword // "") == "") | "passwords")
        ] | join(", ")' <<< "$ANSWERS") || fail "The answers are not valid JSON."
    [ -z "$bad" ] || fail "Not something the system takes: $bad."
    # Partitioning fails, with the old layout already gone, on swap that doesn't fit.
    disk_bytes=$(lsblk -bdno SIZE "$(jq -r .disk <<< "$ANSWERS")" 2>/dev/null || true)
    swap_bytes=$(numfmt --from=iec "$(jq -r .swapSize <<< "$ANSWERS")")
    if [ -n "$disk_bytes" ] && (( swap_bytes + (8 << 30) > disk_bytes )); then
        fail "Not something the system takes: swap size (the disk is too small for it)."
    fi
}

cmd_install() {
    ANSWERS=$(cat "$1")
    # The answers carry plain-text passwords; they are hashed below and the
    # file is not needed past this point.
    rm -f "$1"

    a() { jq -r "$1" <<< "$ANSWERS"; }
    local disk desktop host user user_pass root_pass autologin kernel tz swap
    disk=$(a .disk)
    desktop=$(a .desktop)
    host=$(a .hostname)
    user=$(a .username)
    user_pass=$(a .userPassword)
    root_pass=$(a .rootPassword)
    autologin=$(a '.autoLogin // false')
    kernel=$(a '.kernel // "latest"')
    tz=$(a '.timeZone // "UTC"')
    swap=$(a '.swapSize')
    local -a layouts groups hardware
    mapfile -t layouts < <(a '(.keyboardLayouts // ["us"])[]')
    mapfile -t groups < <(a '(.groups // [])[]')
    mapfile -t hardware < <(a '(.hardware // [])[]')
    local mf mf_dev mf_ssh tmp_tmpfs etc_tmpfs
    mf=$(a '.mainframe.enable // false')
    mf_dev=$(a '.mainframe.device // ""')
    mf_ssh=$(a '.mainframe.linkSsh // false')
    tmp_tmpfs=$(a '.tmpfs.tmp // false')
    etc_tmpfs=$(a '.tmpfs.etc // false')

    [ -b "$disk" ] || fail "$disk is not a block device."
    check_answers
    log "Installing: $(jq -c 'del(.userPassword, .rootPassword)' <<< "$ANSWERS")"

    local config="cakeos"

    stage partition "Partitioning $disk"
    run_step disko --mode disko "$FLAKE_URL/systems/installer/disko-config.nix" \
        --argstr disk "$disk" \
        --argstr swapSize "$swap" \
        || fail "Partitioning $disk failed. The disk may be in use or the layout unsupported."

    stage copy "Copying the flake to $TARGET_ROOT/etc/cakeos"
    mkdir -p "$TARGET_ROOT/etc/cakeos"
    cp -rL "$FLAKE_URL/." "$TARGET_ROOT/etc/cakeos/"
    chmod -R +w "$TARGET_ROOT/etc/cakeos"
    # The upstream commit installed, for `update-cakeos check`.
    cp /etc/cakeos-version.json "$TARGET_ROOT/etc/cakeos/.cakeos-version" 2>/dev/null || true

    stage hardware "Capturing hardware configuration"
    nixos-generate-config --root "$TARGET_ROOT" >> "$LOG_FILE" 2>&1 \
        || fail "nixos-generate-config failed."
    mkdir -p "$TARGET_ROOT/etc/cakeos/gen"
    mv "$TARGET_ROOT/etc/nixos/hardware-configuration.nix" "$TARGET_ROOT/etc/cakeos/gen/$config-hardware.nix"
    rm -rf "$TARGET_ROOT/etc/nixos"

    stage config "Writing your choices into gen/$config.nix"
    local boot_dev virt boot_efi=""
    boot_dev=$(disk_by_id "$disk")
    virt=$(virtual_machine)
    # Booted under BIOS there are no EFI variables to write, so GRUB's EFI half
    # goes to the removable path (EFI/BOOT/BOOTX64.EFI), which any UEFI finds.
    if [ ! -d /sys/firmware/efi ]; then
        boot_efi="  boot.loader.efi.canTouchEfiVariables = false;
  boot.loader.grub.efiInstallAsRemovable = true;"
    fi
    log "Boot: GRUB on $boot_dev, $([ -d /sys/firmware/efi ] && echo UEFI || echo BIOS) firmware; virtual machine: $virt"
    local mainframe=""
    if [ "$mf" = true ]; then
        mainframe="    mainframe = {
      enable = true;
      device = \"$mf_dev\";
      linkSsh = $mf_ssh;
    };"
    fi
    local user_hash root_hash
    user_hash=$(printf '%s' "$user_pass" | mkpasswd -m sha-512 -s)
    root_hash=$(printf '%s' "$root_pass" | mkpasswd -m sha-512 -s)

    cat > "$TARGET_ROOT/etc/cakeos/gen/$config.nix" <<EOF
# Generated by the CakeOS installer. Safe to edit and rebuild.
{ ... }:
{
  networking.hostName = "$host";

  users.users.$user = {
    isNormalUser = true;
    extraGroups = [
      "networkmanager"
      "wheel"
      "video"
      "audio"
    ];
    initialHashedPassword = "$user_hash";
  };
  users.users.root.initialHashedPassword = "$root_hash";

  # GRUB: the BIOS core on this disk, the EFI binary on its ESP.
  boot.loader.grub.devices = [ "$boot_dev" ];
$boot_efi

  cakeos = {
    desktop = "$desktop";
    primaryUser = "$user";
    # The maintainer's certificate, open ports and blocked wacom driver.
    personal.enable = false;
    autoLogin = $autologin;
$mainframe
    kernel = "$kernel";
    virtualMachine = "$virt";
    timeZone = "$tz";
    keyboardLayouts = $(nix_list "${layouts[@]}");
    groups = $(nix_list "${groups[@]}");
    hardware = $(nix_list "${hardware[@]}");
  };

  fileSystems = {
$(if [ "$tmp_tmpfs" = true ]; then
echo '    "/tmp" = { device = "tmpfs"; fsType = "tmpfs"; options = [ "defaults" "size=4G" "mode=1777" ]; };'
echo '    "/var/cache" = { device = "tmpfs"; fsType = "tmpfs"; options = [ "defaults" "size=2G" ]; };'
fi)
$(if [ "$etc_tmpfs" = true ]; then
echo '    "/etc" = { device = "tmpfs"; fsType = "tmpfs"; options = [ "defaults" "size=1G" "mode=755" ]; neededForBoot = true; };'
fi)
  };
}
EOF

    cat > "$TARGET_ROOT/etc/cakeos/systems/installer/disko-params.nix" <<EOF
{ disk = "$disk"; swapSize = "$swap"; }
EOF

    # nixos-install's outputs land on the target, but build directories follow
    # $TMPDIR, which on the ISO is a RAM-backed tmpfs. Keep them on the disk.
    export TMPDIR="$TARGET_ROOT/tmp"
    mkdir -p "$TMPDIR"
    chmod 1777 "$TMPDIR"

    # Nix defaults max-jobs to the core count; budget ~4 GiB per parallel build.
    local gb jobs ncpu nix_conf
    gb=$(ram_gb)
    jobs=$(( gb / 4 ))
    (( jobs < 1 )) && jobs=1
    ncpu=$(nproc 2>/dev/null || echo 1)
    (( jobs > ncpu )) && jobs=$ncpu
    nix_conf="max-jobs = $jobs"

    # The CachyOS kernel's cache only serves that kernel, and every substituter
    # is queried for every path, so it is added only when that kernel is picked,
    # and only until CakeOS's own cache (which the ISO already lists through
    # substituters.nix) serves the kernel too.
    local own_kernel
    own_kernel=$(jq -r 'if .publicKey != null and .servesCachyosKernel then "yes" else empty end' \
        "$TARGET_ROOT/etc/cakeos/modules/cakeos/cakeos-cache.json" 2>/dev/null || true)
    if [ "$kernel" = "cachyos" ] && [ -z "$own_kernel" ]; then
        nix_conf="$nix_conf
extra-substituters = https://cache.xinux.uz
extra-trusted-public-keys = cache.xinux.uz:BXCrtqejFjWzWEB9YuGB7X2MV4ttBur1N8BkwQRdH+0="
    fi
    export NIX_CONFIG="$nix_conf"
    log "Build concurrency: max-jobs=$jobs (RAM ${gb}G, ${ncpu} cores), scratch $TMPDIR"

    stage build "Building the system with max-jobs=$jobs"
    run_step nixos-install --no-root-password \
        --log-format bar-with-logs \
        --flake "$TARGET_ROOT/etc/cakeos#$config" \
        || fail "nixos-install failed. The Nix error is in the log and the crash report."

    rm -rf "${TMPDIR:?}"/nix-build-* 2>/dev/null || true
    stage finished "Installation complete"
}

case "${1:-}" in
    probe) cmd_probe ;;
    online) online ;;
    disks) disks_json ;;
    desktops) desktops_json ;;
    ram-gb) ram_gb ;;
    swap-default) swap_default "$(ram_gb)" ;;
    check) ANSWERS=$(cat "$2"); check_answers ;;
    timezones) cmd_timezones ;;
    mainframe) cmd_mainframe "${2:-}" "${3:-}" ;;
    kernel) cmd_kernel "${2:-}" "${3:-}" ;;
    wifi-scan) cmd_wifi_scan ;;
    wifi-connect) cmd_wifi_connect "${2:?SSID}" ;;
    install) cmd_install "${2:?answers file}" ;;
    *)
        sed -n 's/^#   cake-install-backend/cake-install-backend/p' "$0" >&2
        exit 2
        ;;
esac
