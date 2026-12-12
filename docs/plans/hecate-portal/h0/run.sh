#!/usr/bin/env bash
# H0: David's PC checks for the hecate portal plan (docs/plans/hecate-portal.md, task H0).
#
#   ./run.sh [--hevc FILE] [--av1 FILE] [--only a,b] [--skip a,b] [--no-sudo]
#
# Steps (in this order): sys gpu dmabuf va net hwdec usb portals btpair
#   sys..net  run by themselves, read-only, about a minute.
#   hwdec     plays a 4K HEVC and a 4K AV1 clip in mpv for 10 s each (a window opens).
#   usb       asks you to plug in a USB stick.
#   portals   records the portal D-Bus calls while you use Zen, Discord, OBS and Steam.
#   btpair    records BlueZ while you try to pair a Bluetooth device that needs a PIN/passkey.
#
# Nothing is uploaded and nothing on the system is changed (the USB step mounts your stick
# read-only and unmounts it again). Everything goes to ~/h0-results/<time>/ and is packed into
# ~/h0-results-<time>.tar.gz; send that file back. Home path, host name and the last
# half of every MAC address are masked before packing, but skim portal-calls.txt: it can hold
# file names and window titles.
#
# Missing tools (vainfo, wayland-info, drm_info, mpv, ffmpeg, ...) are fetched from nixpkgs
# with `nix build`; that needs network and flakes, which a CakeOS machine has.

set -u
export LC_ALL=C

ONLY=""; SKIP=""; HEVC=""; AV1=""; NOSUDO=0; QUIET=0
while [ $# -gt 0 ]; do
    case $1 in
        --only) ONLY=$2; shift 2 ;;
        --skip) SKIP=$2; shift 2 ;;
        --hevc) HEVC=$(realpath -- "$2" 2>/dev/null || echo "$2"); shift 2 ;;
        --av1) AV1=$(realpath -- "$2" 2>/dev/null || echo "$2"); shift 2 ;;
        --no-sudo) NOSUDO=1; shift ;;
        --quiet) QUIET=1; shift ;;
        -h|--help) sed -n '2,24p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 2 ;;
    esac
done

for f in "$HEVC" "$AV1"; do
    [ -n "$f" ] && [ ! -f "$f" ] && { echo "file not found: $f" >&2; exit 2; }
done
STAMP=$(date +%Y%m%d-%H%M%S)
OUT=$HOME/h0-results/$STAMP
mkdir -p "$OUT"
cd "$OUT" || exit 1
exec > >(tee -a "$OUT/run.log") 2>&1

want() { # step name
    [ -n "$ONLY" ] && { case ",$ONLY," in *",$1,"*) return 0 ;; *) return 1 ;; esac; }
    case ",$SKIP," in *",$1,"*) return 1 ;; esac
    return 0
}
say() { printf '\n== %s\n' "$*"; }
ask() { # prompt -> $REPLY
    printf '%s ' "$1"
    read -r REPLY || REPLY=""
}
section() { # file title
    printf '\n##### %s\n' "$1"
}
cap() { # run a command, show its output under a heading, never fail
    printf '\n$ %s\n' "$*"
    "$@" 2>&1
    printf '[exit %s]\n' "$?"
}
resolve() { # command name, nixpkgs attribute -> prints an absolute path, or fails
    local n=$1 a=${2:-$1} p
    if command -v "$n" >/dev/null 2>&1; then command -v "$n"; return 0; fi
    command -v nix >/dev/null 2>&1 || return 1
    while read -r p; do
        [ -x "$p/bin/$n" ] && { echo "$p/bin/$n"; return 0; }
    done < <(nix --extra-experimental-features 'nix-command flakes' build --no-link --print-out-paths "nixpkgs#$a^*" 2>>"$OUT/nix.log")
    return 1
}
tool() { # like resolve, but says so when it fails
    local p
    p=$(resolve "$@") || { echo "MISSING: $1 (not installed and nix could not fetch it)" >&2; return 1; }
    echo "$p"
}

[ -d /run/opengl-driver/lib/dri ] && export LIBVA_DRIVERS_PATH=${LIBVA_DRIVERS_PATH:-/run/opengl-driver/lib/dri}

# GPU card directories (amdgpu or not): /sys/class/drm/cardN/device
gpu_devs() { for d in /sys/class/drm/card[0-9]*/device; do [ -e "$d/vendor" ] && echo "$d"; done; }

fdinfo_dump() { # pid...: every DRM fdinfo of those pids (all of ours when none are given)
    local pids=("$@") pid fd seen
    [ ${#pids[@]} -eq 0 ] && mapfile -t pids < <(find /proc -maxdepth 1 -regex '/proc/[0-9]+' -user "$(id -u)" -printf '%f\n' 2>/dev/null)
    for pid in "${pids[@]}"; do
        seen=" "
        for fd in /proc/"$pid"/fdinfo/*; do
            [ -r "$fd" ] || continue
            grep -q '^drm-driver:' "$fd" 2>/dev/null || continue
            id=$(sed -n 's/^drm-client-id:[[:space:]]*//p' "$fd")
            case "$seen" in *" $id "*) continue ;; esac
            seen="$seen$id "
            printf '\n-- pid %s (%s) fd %s\n' "$pid" "$(cat /proc/"$pid"/comm 2>/dev/null)" "${fd##*/}"
            grep -E '^(drm-|pos:|flags:)' "$fd"
        done
    done
}

# ------------------------------------------------------------------ sys
step_sys() {
    say "sys: system, session, outputs"
    {
        section sys
        cap uname -a
        cap cat /etc/os-release
        cap hecate msg version
        cap hecate msg -j outputs
        cap hecate msg -j version
        cap loginctl show-session "${XDG_SESSION_ID:-self}" -p Id -p Type -p Class -p State -p Active -p Remote -p Seat -p VTNr -p Display
        printf '\nenvironment:\n'
        env | grep -E '^(XDG_|WAYLAND_|DISPLAY|LIBVA|MESA|GBM|__GL|VK_|NIXOS_OZONE|QT_QPA|GDK_BACKEND|XCURSOR)' | sort
        cap pgrep -a -u "$(id -u)" 'hecate|pipewire|wireplumber|xdg-desktop|xdg-document|udisks|bluetoothd|NetworkManager|polkit'
        cap systemctl --user list-units --no-pager 'xdg-*' 'pipewire*' 'wireplumber*' 'hecate*'
        LSPCI=$(tool lspci pciutils) && { cap "$LSPCI" -nnk -d ::0300; cap "$LSPCI" -nnk -d ::0302; cap "$LSPCI" -nnk -d ::0380; }
    } >01-sys.txt
}

# ------------------------------------------------------------------ gpu
step_gpu() {
    say "gpu: amdgpu gpu_metrics, sysfs, DRM fdinfo (idle)"
    {
        section gpu
        local d f
        for d in $(gpu_devs); do
            printf '\n=== %s\n' "$d"
            printf 'vendor %s device %s driver %s\n' "$(cat "$d/vendor")" "$(cat "$d/device")" "$(basename "$(readlink -f "$d/driver")")"
            for f in gpu_busy_percent mem_busy_percent mem_info_vram_used mem_info_vram_total mem_info_gtt_used mem_info_gtt_total \
                     mem_info_vis_vram_used mem_info_vis_vram_total power_dpm_force_performance_level pp_power_profile_mode; do
                [ -r "$d/$f" ] && { printf '%s: ' "$f"; cat "$d/$f"; }
            done
            for f in pp_dpm_sclk pp_dpm_mclk pp_dpm_fclk pp_dpm_socclk pp_dpm_dcefclk; do
                [ -r "$d/$f" ] && { printf '%s:\n' "$f"; cat "$d/$f"; }
            done
            if [ -r "$d/gpu_metrics" ]; then
                printf 'gpu_metrics: %s bytes; header (structure_size u16, format_revision u8, content_revision u8): ' "$(stat -c %s "$d/gpu_metrics")"
                od -An -tu1 -N4 "$d/gpu_metrics"
                # three samples a second apart, as hex, so the parser can be checked against moving values
                for i in 1 2 3; do
                    printf 'gpu_metrics sample %s:\n' "$i"
                    od -An -v -tx1 "$d/gpu_metrics"
                    sleep 1
                done
            else
                echo "gpu_metrics: not readable here"
            fi
            for h in "$d"/hwmon/hwmon*; do
                [ -d "$h" ] || continue
                printf '\n-- %s (%s)\n' "$h" "$(cat "$h/name" 2>/dev/null)"
                for f in "$h"/{temp,power,fan,freq,in,curr,pwm}*; do
                    [ -r "$f" ] && printf '%s=%s\n' "${f##*/}" "$(cat "$f" 2>/dev/null)"
                done
            done
        done
        printf '\n=== other hwmon (CPU, disks, boards)\n'
        for h in /sys/class/hwmon/hwmon*; do
            printf '%s %s: ' "$h" "$(cat "$h/name" 2>/dev/null)"
            ls "$h" | grep -E '^(temp|fan|power|in)[0-9]+_input$|^power[0-9]+_average$' | tr '\n' ' '
            echo
        done
        printf '\n=== DRM fdinfo, every process of ours with a DRM fd (idle desktop)\n'
        fdinfo_dump
    } >02-gpu.txt
}

# ------------------------------------------------------------------ dmabuf
step_dmabuf() {
    say "dmabuf: formats and modifiers"
    {
        section dmabuf
        local wi di
        wi=$(tool wayland-info wayland-utils) && cap "$wi"
        di=$(tool drm_info) && {
            cap "$di"
            "$di" -j >03-drm_info.json 2>/dev/null
        }
    } >03-dmabuf.txt
    echo "(the compositor's own ext-image-copy-capture offers are P0's job; this gives the scanout planes' IN_FORMATS and the linux-dmabuf globals)"
}

# ------------------------------------------------------------------ va
step_va() {
    say "va: vainfo (decoders and encoders)"
    {
        section va
        local v r
        if v=$(tool vainfo libva-utils); then
            cap "$v"
            for r in /dev/dri/renderD*; do
                [ -e "$r" ] && cap "$v" --display drm --device "$r"
            done
            printf '\nEncode entry points seen (VAEntrypointEncSlice/EncSliceLP/EncPicture):\n'
            for r in /dev/dri/renderD*; do
                [ -e "$r" ] && { echo "$r"; "$v" --display drm --device "$r" 2>&1 | grep -E 'Enc(Slice|SliceLP|Picture)' | sed 's/^ */  /'; }
            done
        fi
        printf 'LIBVA_DRIVERS_PATH=%s LIBVA_DRIVER_NAME=%s\n' "${LIBVA_DRIVERS_PATH:-}" "${LIBVA_DRIVER_NAME:-}"
        cap ls -l /dev/dri
        cap id
    } >04-va.txt
}

# ------------------------------------------------------------------ net
mask_mac() { sed -E 's/\b([0-9A-Fa-f]{2}:[0-9A-Fa-f]{2}:[0-9A-Fa-f]{2}):[0-9A-Fa-f]{2}:[0-9A-Fa-f]{2}:[0-9A-Fa-f]{2}\b/\1:XX:XX:XX/g'; }
step_net() {
    say "net: Wi-Fi and Bluetooth hardware (no network names, no addresses)"
    {
        section net
        local LSPCI LSUSB
        LSPCI=$(tool lspci pciutils) && { cap "$LSPCI" -nnk -d ::0280; cap "$LSPCI" -nnk -d ::0d11; cap "$LSPCI" -nnk -d ::0200; }
        printf '\nUSB devices (Bluetooth / Wi-Fi dongles show here):\n'
        LSUSB=$(tool lsusb usbutils) && "$LSUSB" 2>&1 | mask_mac
        cap rfkill list
        cap nmcli -t -f DEVICE,TYPE,STATE device
        printf '\nwireless drivers/firmware from the kernel log:\n'
        dmesg 2>/dev/null | grep -iE 'iwlwifi|ath1[0-2]k|ath9k|mt76|mt79|rtw8|rtl8|brcm|Bluetooth: hci|btusb|btmtk|btintel|btrtl|firmware.*(wifi|bluetooth)' | head -60 \
            || echo "(dmesg is restricted for your user; fine)"
        cap bluetoothctl show
        cap bluetoothctl list
        printf '\nPaired Bluetooth devices (names and types only):\n'
        bluetoothctl devices Paired 2>/dev/null | while read -r _ mac name; do
            printf '%s\n' "- $name"
            bluetoothctl info "$mac" 2>/dev/null | grep -E 'Icon:|Class:|Modalias:|Bonded:|Trusted:|Paired:|LegacyPairing:|Connected:' | sed 's/^/    /'
        done
        local iw
        if iw=$(tool iw); then
            cap "$iw" dev
            "$iw" phy 2>/dev/null | grep -E '^Wiphy|Band [0-9]|HE |EHT |VHT |HT |Supported interface modes|\* (managed|AP|P2P)' | head -40
        fi
        printf '\nNetworkManager VPN plugins that are around:\n'
        ls /run/current-system/sw/lib/NetworkManager/VPN 2>/dev/null
    } 2>&1 | mask_mac >05-net.txt
}

# ------------------------------------------------------------------ hwdec
mpv_run() { # label hwdec file
    local label=$1 hw=$2 file=$3 log="$OUT/mpv-$1.log" pid i busy=0 n=0 b
    echo "  running: $label (hwdec=$hw)"
    ( TIMEFORMAT='time: %R real, %U user, %S sys'
      time "$MPV" --no-config --no-audio --hwdec="$hw" --hwdec-codecs=all --length=10 \
          --msg-level=cplayer=info,vd=v,vo=v,ffmpeg/video=v \
          --term-status-msg='STATUS hwdec=${hwdec-current} drop=${frame-drop-count} decdrop=${decoder-frame-drop-count} fps=${estimated-vf-fps} vo=${current-vo} size=${width}x${height}' \
          "$file" ) >"$log" 2>&1 &
    pid=$!
    sleep 5
    local mp
    mp=$(pgrep -P "$pid" -x mpv | head -1); [ -z "$mp" ] && mp=$(pgrep -n -x mpv)
    {
        printf '\n=== %s: fdinfo of mpv (pid %s) at 5 s\n' "$label" "$mp"
        [ -n "$mp" ] && fdinfo_dump "$mp"
    } >>"$OUT/06-hwdec-fdinfo.txt"
    for i in 1 2 3 4 5 6 7 8; do
        for d in $(gpu_devs); do
            b=$(cat "$d/gpu_busy_percent" 2>/dev/null) && { busy=$((busy + b)); n=$((n + 1)); }
        done
        sleep 0.5
    done
    wait "$pid"
    {
        echo "--- $label ---"
        grep -E 'Using hardware decoding|Video decoder|VO:|Failed to|failed|Could not|Falling back|not supported|vaapi' "$log" | sort -u | head -12
        grep -a 'STATUS ' "$log" | tail -1 | sed 's/.*STATUS /STATUS /'
        grep -a '^time:' "$log"
        [ "$n" -gt 0 ] && echo "gpu_busy_percent mean while playing: $((busy / n))% over $n samples"
        echo
    } >>"$OUT/06-hwdec.txt"
}
step_hwdec() {
    say "hwdec: mpv --hwdec=vaapi on 4K HEVC and AV1 (two windows, 10 s each, three modes)"
    : >06-hwdec.txt; : >06-hwdec-fdinfo.txt
    MPV=$(tool mpv) || return
    local ff probe
    ff=$(resolve ffmpeg ffmpeg-full) ; probe=$(resolve ffprobe ffmpeg-full)
    if { [ -z "$HEVC" ] || [ -z "$AV1" ]; } && [ -n "$ff" ]; then
        echo "  no --hevc/--av1 file given: making a synthetic 4K60 clip with ffmpeg (a real file is better:"
        echo "  pass --hevc FILE --av1 FILE next time; synthetic test patterns decode much easier)"
        mkdir -p "$OUT/clips"
        [ -z "$HEVC" ] && "$ff" -v error -y -f lavfi -i testsrc2=size=3840x2160:rate=60:duration=10 -c:v libx265 -preset ultrafast -crf 26 -pix_fmt yuv420p "$OUT/clips/hevc.mp4" </dev/null && HEVC=$OUT/clips/hevc.mp4 && echo synthetic >"$OUT/clips/hevc.synthetic"
        [ -z "$AV1" ] && "$ff" -v error -y -f lavfi -i testsrc2=size=3840x2160:rate=60:duration=10 -c:v libsvtav1 -preset 10 -crf 38 -pix_fmt yuv420p "$OUT/clips/av1.mkv" </dev/null && AV1=$OUT/clips/av1.mkv && echo synthetic >"$OUT/clips/av1.synthetic"
    fi
    for f in "$HEVC" "$AV1"; do
        [ -n "$f" ] && [ -n "$probe" ] && {
            echo "--- ffprobe $(basename "$f") ---" >>06-hwdec.txt
            "$probe" -v error -select_streams v:0 -show_entries stream=codec_name,profile,width,height,pix_fmt,r_frame_rate,bit_rate,color_transfer \
                -of default=nw=1 "$f" >>06-hwdec.txt 2>&1
        }
    done
    local m
    for pair in "hevc:$HEVC" "av1:$AV1"; do
        name=${pair%%:*}; file=${pair#*:}
        [ -f "$file" ] || { echo "  no $name file, skipping" | tee -a 06-hwdec.txt; continue; }
        for m in vaapi vaapi-copy no; do
            mpv_run "$name-$m" "$m" "$file"
        done
    done
    echo "  result summary:"; grep -aE '^---|STATUS|^time|gpu_busy' 06-hwdec.txt | sed 's/^/    /'
}

# ------------------------------------------------------------------ usb
step_usb() {
    say "usb: does udisks/polkit let your session mount a stick without a password?"
    {
        section usb
        cap loginctl show-session "${XDG_SESSION_ID:-self}" -p Active -p Remote -p Type -p Class -p Seat
        cap id
        printf '\npkcheck (exit 0 = allowed without asking, 2 = would ask for a password, 1 = refused):\n'
        local a
        for a in filesystem-mount filesystem-mount-system filesystem-mount-other-seat filesystem-unmount-others \
                 eject-media power-off-drive encrypted-unlock encrypted-unlock-system loop-setup; do
            pkcheck --action-id "org.freedesktop.udisks2.$a" --process $$ >/dev/null 2>&1
            printf '  org.freedesktop.udisks2.%-28s -> exit %s\n' "$a" "$?"
        done
        cap systemctl is-active udisks2.service
        cap busctl --system tree org.freedesktop.UDisks2 --no-pager
    } >07-usb.txt 2>&1

    echo
    ask "Plug a USB stick in now (one you do not mind being mounted read-only) and press Enter, or type s to skip:"
    [ "$REPLY" = s ] && { echo "(stick part skipped)" >>07-usb.txt; return; }
    local before after dev
    before=$(lsblk -rno PATH,TYPE | sort)
    ( udisksctl monitor >"$OUT/07-udisks-monitor.txt" 2>&1 & echo $! >"$OUT/.mon" ) ; sleep 0.1
    ask "Press Enter once the stick is plugged in (give it 5 seconds to appear first):"
    sleep 2
    after=$(lsblk -rno PATH,TYPE | sort)
    {
        printf '\nnew block devices after plugging:\n'
        comm -13 <(echo "$before") <(echo "$after")
        printf '\nDid anything mount by itself? (findmnt for /run/media):\n'
        findmnt -rno SOURCE,TARGET,OPTIONS | grep -E '/run/media|/media' || echo "nothing mounted at /run/media"
    } >>07-usb.txt 2>&1
    cat "$OUT/07-usb.txt" | tail -12
    dev=$(comm -13 <(echo "$before") <(echo "$after") | awk '$2=="part"{print $1; exit}')
    [ -z "$dev" ] && dev=$(comm -13 <(echo "$before") <(echo "$after") | awk '$2=="disk"{print $1; exit}')
    if [ -n "$dev" ] && ! findmnt -rn "$dev" >/dev/null; then
        echo "  mounting $dev read-only as your user (20 s limit; a password dialog counts as 'asks')"
        {
            printf '\n$ udisksctl mount -b %s -o ro\n' "$dev"
            timeout 20 udisksctl mount -b "$dev" -o ro </dev/null 2>&1; printf '[exit %s]\n' "$?"
            printf '$ udisksctl unmount -b %s\n' "$dev"
            timeout 20 udisksctl unmount -b "$dev" </dev/null 2>&1; printf '[exit %s]\n' "$?"
            cap udisksctl info -b "$dev"
        } >>07-usb.txt
    fi
    ask "Did a password dialog (or any prompt) appear, for the plug-in or for that mount? (y/n/describe):"
    printf '\nusb prompt appeared: %s\n' "$REPLY" >>"$OUT/answers.txt"
    kill "$(cat "$OUT/.mon" 2>/dev/null)" 2>/dev/null
    ask "You can unplug the stick now. Press Enter:"
}

# ------------------------------------------------------------------ portals
step_portals() {
    say "portals: record the portal calls while you use real apps"
    {
        section portals
        cap busctl --user tree org.freedesktop.portal.Desktop --no-pager
        cap busctl --user introspect org.freedesktop.portal.Desktop /org/freedesktop/portal/desktop --no-pager
        for f in "$HOME"/.config/xdg-desktop-portal/*.conf /etc/xdg/xdg-desktop-portal/*.conf \
                 /run/current-system/sw/share/xdg-desktop-portal/*.conf /run/current-system/sw/share/xdg-desktop-portal/portals/*.portal; do
            [ -e "$f" ] && { printf '\n--- %s\n' "$f"; cat "$f"; }
        done
        printf '\nXDG_DESKTOP_PORTAL_DIR=%s XDG_CURRENT_DESKTOP=%s\n' "${XDG_DESKTOP_PORTAL_DIR:-}" "${XDG_CURRENT_DESKTOP:-}"
    } >08-portal-setup.txt 2>&1

    local mon names
    dbus-monitor --session \
        "type='method_call',path_namespace='/org/freedesktop/portal'" \
        "destination='org.freedesktop.portal.Desktop'" \
        "sender='org.freedesktop.portal.Desktop'" \
        "type='signal',interface='org.freedesktop.portal.Request'" \
        "type='signal',interface='org.freedesktop.portal.Session'" \
        >"$OUT/portal-calls.txt" 2>&1 &
    mon=$!
    ( while :; do date +%T; busctl --user list --no-pager 2>/dev/null; sleep 10; done >"$OUT/portal-bus-names.txt" ) &
    names=$!
    cat <<'TXT'

  Recording the session bus (portal calls only). Now, with this window left open, do each of
  these once, in any order, and note anything that failed or looked wrong:

    Zen:      a file upload dialog (any site's "choose file"), a "Save as" on an image, a screen
              share (e.g. https://mozilla.github.io/webrtc-landing/gum_test.html or a Meet call),
              a site notification, and an "open with" of a downloaded file
    Discord:  start a screen share (Go Live), then stop it; open the file picker via an attachment
    OBS:      add a "Screen Capture (PipeWire)" source and a "Window Capture (PipeWire)" source,
              pick something, watch it for 10 seconds, remove them
    Steam:    open it, then start Remote Play or take a screenshot (F12) if you can

  Skip any you do not use. Press Enter here when you are done.
TXT
    read -r _
    kill "$mon" "$names" 2>/dev/null
    sleep 0.3
    wc -l "$OUT/portal-calls.txt" | sed 's/^/  captured lines: /'
    {
        echo
        printf '\nportal-calls summary (method calls by interface.member):\n'
        grep -aE '^method call' "$OUT/portal-calls.txt" | sed -E 's/.*interface=([^;]+); member=([^ ]+).*/\1.\2/' | sort | uniq -c | sort -rn
    } >>08-portal-setup.txt
    ask "Which of the four apps did you use, and what failed or felt off? (one line):"
    printf '\nportals: %s\n' "$REPLY" >>"$OUT/answers.txt"
}

# ------------------------------------------------------------------ btpair
step_btpair() {
    say "btpair: does a PIN/passkey Bluetooth device pair today? (it should fail: the shell has no pairing agent)"
    local SUDO="" mon jr
    if [ "$(id -u)" -ne 0 ] && [ "$NOSUDO" -eq 0 ]; then
        echo "  sudo is used only to read the BlueZ D-Bus traffic and the bluetooth journal."
        sudo -v && SUDO=sudo || echo "  no sudo: the journal and D-Bus parts will be thinner."
    fi
    {
        section btpair
        cap bluetoothctl show
        cap systemctl is-active bluetooth.service
    } >09-btpair.txt 2>&1
    cat <<'TXT'

  Use the shell exactly as you normally would: open the quick panel's Bluetooth list and pair a
  device that asks for a PIN or a passkey (a keyboard, a phone, headphones that show a code).
  If you have no such device, a phone works: start pairing from the phone's Bluetooth screen.
  Try it for about a minute, whatever happens. Press Enter here when you have tried.
TXT
    ask "Press Enter to start recording, then do the pairing:"
    $SUDO dbus-monitor --system "sender='org.bluez'" "destination='org.bluez'" >"$OUT/bluez-dbus.txt" 2>&1 &
    mon=$!
    $SUDO journalctl -f -u bluetooth -o short-precise --since now >"$OUT/bluez-journal.txt" 2>&1 &
    jr=$!
    read -r _ || true
    $SUDO kill "$mon" "$jr" 2>/dev/null; kill "$mon" "$jr" 2>/dev/null
    {
        printf '\nBlueZ journal lines mentioning agents or pairing:\n'
        grep -aiE 'agent|pair|passkey|pin|reject|auth|fail' "$OUT/bluez-journal.txt" | head -40 | mask_mac
        printf '\nAgent calls seen on the bus (RequestPinCode/RequestPasskey/RequestConfirmation/DisplayPasskey/RequestAuthorization/AuthorizeService):\n'
        grep -aoE 'member=(RequestPinCode|RequestPasskey|RequestConfirmation|DisplayPasskey|DisplayPinCode|RequestAuthorization|AuthorizeService|RegisterAgent|RequestDefaultAgent)' "$OUT/bluez-dbus.txt" | sort | uniq -c
        printf '\nBlueZ objects after the attempt (Paired/Bonded/Trusted per device, addresses masked):\n'
        bluetoothctl devices 2>/dev/null | mask_mac
    } >>09-btpair.txt
    ask "What kind of device was it?"
    printf '\nbt device: %s\n' "$REPLY" >>"$OUT/answers.txt"
    ask "Did it pair? What did the shell show (a code, a dialog, nothing, an error)?"
    printf 'bt result: %s\n' "$REPLY" >>"$OUT/answers.txt"
    ask "Anything pairs today that PIN-only devices do not (headphones, a pad)? (one line):"
    printf 'bt works today: %s\n' "$REPLY" >>"$OUT/answers.txt"
}

# ------------------------------------------------------------------ run
: >"$OUT/answers.txt"
echo "H0 PC script, writing to $OUT"
[ -t 0 ] || { echo "run this in a terminal (some steps ask you things)"; exit 1; }
for s in sys gpu dmabuf va net hwdec usb portals btpair; do
    want "$s" && "step_$s"
done

if [ "$QUIET" -eq 0 ]; then
    say "last questions"
    ask "How many monitors, their resolution/refresh, and is VRR on? (one line):"
    printf 'monitors: %s\n' "$REPLY" >>"$OUT/answers.txt"
    ask "Anything else odd about this PC the plan should know? (one line, or Enter):"
    printf 'notes: %s\n' "$REPLY" >>"$OUT/answers.txt"
fi

say "masking and packing"
host=$(hostname)
for f in "$OUT"/*.txt "$OUT"/*.log "$OUT"/*.json; do
    [ -f "$f" ] || continue
    sed -i -E "s#$HOME#~#g; s#\\b$host\\b#<host>#g" "$f"
    mask_mac <"$f" >"$f.tmp" && mv "$f.tmp" "$f"
done
rm -f "$OUT/.mon"
TAR=$HOME/h0-results-$STAMP.tar.gz
tar -C "$HOME/h0-results" -czf "$TAR" "$STAMP"
echo
echo "Done. Send back: $TAR ($(du -h "$TAR" | cut -f1))"
echo "Skim $OUT/portal-calls.txt first if you like: it can hold file names and window titles."
