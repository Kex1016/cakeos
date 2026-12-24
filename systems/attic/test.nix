# NixOS VM test of the appliance system against a local S3 (Garage), as
# checks.x86_64-linux.attic-appliance. Plain nixpkgs, no flake inputs:
#
#   nix build .#checks.x86_64-linux.attic-appliance
#   nix-build -E 'import ./systems/attic/test.nix { pkgs = import <nixpkgs> { }; }'
#   (append .driverInteractive and run bin/nixos-test-driver to poke at it)
#
# Nodes (the test network numbers them in name order): attic 192.168.1.1, the appliance;
# proxy 192.168.1.2, standing in for the VPS reverse proxy, the only address allowed to reach
# atticd, and for a CakeOS machine pushing to the cache; s3 192.168.1.3, Garage, which also
# plays a stranger on the network.
#
# What it walks through: an unconfigured first boot (SSH-only firewall, atticd down), the
# state setup would write, a reboot into a configured appliance (rendered network, host name,
# firewall, atticd on S3, Litestream), a CI-style token and push, the cache's own key into
# nix.conf (an Apply), substituting from it, a Litestream restore, another reboot, and the
# kiosk unit with a stand-in until the dashboard exists.
{ pkgs }:
let
    inherit (pkgs) lib;

    accessKey = "GK0123456789abcdef01234567";
    secretKey = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    atticIP = "192.168.1.1";
    proxyIP = "192.168.1.2";
    s3IP = "192.168.1.3";

    # Made at build time: the RS256 token secret atticd needs, and an SSH key for the proxy.
    fixtures = pkgs.runCommand "attic-test-fixtures" { nativeBuildInputs = [ pkgs.openssl pkgs.openssh ]; } ''
        mkdir $out
        {
            echo "AWS_ACCESS_KEY_ID=${accessKey}"
            echo "AWS_SECRET_ACCESS_KEY=${secretKey}"
            echo "ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64=$(openssl genrsa -traditional 4096 | base64 -w0)"
        } > $out/secrets.env
        ssh-keygen -q -t ed25519 -N "" -C ci@proxy -f $out/id_ed25519
    '';

    # What the setup app would write.
    settings = pkgs.writeText "settings.toml" ''
        schema_version = 1
        hostname = "attic-test"

        [network]
        mode = "static"
        interface = "eth1"
        address = "${atticIP}"
        prefix = 24
        dns = ["${s3IP}"]

        [ssh]
        authorized_keys = [ "@KEY@" ]

        [storage]
        endpoint = "http://${s3IP}:3900"
        region = "garage"
        bucket = "attic"

        [attic]
        public_url = "http://${atticIP}:8080/"
        cache_name = "cakeos"
        allowed_proxy = "${proxyIP}"
        # Known once the cache exists (the Apply subtest fills it in).
        public_key = ""

        [backup]
        litestream = true
    '';
in
pkgs.testers.runNixOSTest {
    name = "attic-appliance";

    nodes = {
        attic =
            { pkgs, ... }:
            {
                imports = [ ./configuration.nix ];

                virtualisation = {
                    cores = 4;
                    memorySize = 3072;
                    diskSize = 4096;
                    # Proxmox's VirtIO-GPU, 2D.
                    qemu.options = [
                        "-vga none"
                        "-device virtio-gpu-pci,xres=1280,yres=800"
                    ];
                };

                # Until the dashboard exists: a terminal in its place, so the kiosk unit is
                # exercised (cage on pixman on tty1 as attic-kiosk).
                cakeos.attic.kiosk = {
                    enable = true;
                    program = "${pkgs.foot}/bin/foot sh -c 'echo CakeOS Attic kiosk stand-in; id; exec sleep infinity'";
                };
                fonts.packages = [ pkgs.dejavu_fonts ];

                environment.systemPackages = [ pkgs.sqlite ];
            };

        proxy =
            { pkgs, ... }:
            {
                environment.systemPackages = [
                    pkgs.attic-client
                    pkgs.curl
                ];
            };

        s3 =
            { pkgs, ... }:
            {
                services.garage = {
                    enable = true;
                    package = pkgs.garage_2;
                    settings = {
                        replication_factor = 1;
                        rpc_bind_addr = "127.0.0.1:3901";
                        rpc_public_addr = "127.0.0.1:3901";
                        rpc_secret = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
                        s3_api = {
                            s3_region = "garage";
                            api_bind_addr = "0.0.0.0:3900";
                        };
                    };
                };
                networking.firewall.allowedTCPPorts = [ 3900 ];
                environment.systemPackages = [
                    pkgs.curl
                    pkgs.netcat
                ];
                virtualisation.diskSize = 2048;
            };
    };

    testScript = ''
        import re

        def payload(name):
            """A store path that only the proxy has, as a CakeOS machine's build would be."""
            proxy.succeed(f"echo '{name} '$(date +%s%N) > /tmp/{name}")
            return proxy.succeed(f"nix-store --add /tmp/{name}").strip()

        start_all()

        with subtest("Garage: one node, a bucket and a key"):
            s3.wait_for_unit("garage.service")
            s3.wait_for_open_port(3901)
            node_id = s3.succeed("garage status | tail -n1 | awk '{ print $1 }'").strip()
            s3.succeed(
                f"garage layout assign -c 1G -z test {node_id}",
                "garage layout apply --version 1",
                "garage key import ${accessKey} ${secretKey} --yes",
                "garage bucket create attic",
                "garage bucket allow --read --write --owner attic --key ${accessKey}",
            )
            s3.wait_for_open_port(3900)

        with subtest("First boot before setup: SSH-only firewall, nothing half-configured"):
            attic.wait_for_unit("multi-user.target")
            attic.fail("systemctl is-active cakeos-attic-render.service")
            attic.succeed("systemctl is-active cakeos-attic-firewall.service")
            rules = attic.succeed("nft list table inet cakeos_attic")
            assert "dport 22 accept" in rules and "8080" not in rules, rules
            attic.fail("systemctl is-active atticd.service")
            attic.fail("systemctl is-active litestream.service")
            attic.wait_for_unit("sshd.service")
            s3.succeed("nc -z -w 5 ${atticIP} 22")

        with subtest("Setup writes the state; the appliance reboots into it"):
            pubkey = attic.succeed("cat ${fixtures}/id_ed25519.pub").strip()
            attic.succeed(
                f"sed 's|@KEY@|{pubkey}|' ${settings} > /var/lib/cakeos-attic/settings.toml",
                "install -m 0600 ${fixtures}/secrets.env /var/lib/cakeos-attic/secrets.env",
            )
            attic.shutdown()
            attic.start()
            attic.wait_for_unit("cakeos-attic-render.service")
            attic.wait_for_unit("atticd.service")
            attic.wait_for_open_port(8080)
            attic.wait_for_unit("litestream.service")

        with subtest("Rendered host name, network and firewall are the ones in use"):
            assert attic.succeed("cat /proc/sys/kernel/hostname").strip() == "attic-test"
            attic.succeed("test -L /run/systemd/network/10-cakeos-attic.network")
            attic.wait_until_succeeds("networkctl status eth1 | grep -q 10-cakeos-attic.network")
            attic.succeed("ip -4 addr show eth1 | grep -q 'inet ${atticIP}/24'")
            rules = attic.succeed("nft list table inet cakeos_attic")
            assert "ip saddr ${proxyIP} tcp dport 8080 accept" in rules, rules
            code = proxy.succeed("curl -s -o /dev/null -w '%{http_code}' --max-time 10 http://${atticIP}:8080/").strip()
            assert code != "000", "the proxy can't reach atticd"
            s3.fail("curl -s --max-time 5 http://${atticIP}:8080/")
            s3.succeed("nc -z -w 5 ${atticIP} 22")

        with subtest("SSH: root with the key from settings, nobody else"):
            proxy.succeed("install -m 0600 ${fixtures}/id_ed25519 /root/id")
            ssh = "ssh -i /root/id -o StrictHostKeyChecking=no -o BatchMode=yes"
            proxy.succeed(f"{ssh} root@${atticIP} true")
            proxy.fail(f"{ssh} atticd@${atticIP} true")

        with subtest("A CI push token, a cache, a push through the proxy's address"):
            token = attic.succeed(
                "atticd-atticadm make-token --sub ci --validity 1y "
                "--create-cache cakeos --push cakeos --pull cakeos --configure-cache cakeos"
            ).strip()
            proxy.succeed(f"attic login appliance http://${atticIP}:8080 {token}")
            # ctl's bootstrap unit has already made the cache; the push below proves it.
            first = payload("first")
            proxy.succeed(f"attic push cakeos {first}")
            # attic prints the cache info on stderr.
            info = proxy.succeed("attic cache info cakeos 2>&1")
            found = re.search(r"Public Key: (\S+)", info)
            assert found, info
            public_key = found.group(1)

        with subtest("Uploads look chunks and NARs up by hash, not by reading every row"):
            # The two lookups as atticd writes them (server/src/database/mod.rs).
            for table, where in {
                "chunk": "chunk_hash = 'x' AND state = 'V' AND compression = 'zstd'",
                "nar": "nar_hash = 'x' AND state = 'V'",
            }.items():
                plan = attic.succeed(
                    "sqlite3 /var/lib/cakeos-attic/atticd/server.db "
                    f"\"EXPLAIN QUERY PLAN SELECT id FROM {table} WHERE {where} LIMIT 1\""
                )
                assert f"{table}_hash=?" in plan, plan

        with subtest("Apply: the cache's key into settings, nix.conf rendered, nix-daemon restarted"):
            attic.succeed(
                f"sed -i 's|^public_key = .*|public_key = \"{public_key}\"|' /var/lib/cakeos-attic/settings.toml",
                "systemctl restart cakeos-attic-render.service cakeos-attic-firewall.service",
                "systemctl try-restart nix-daemon.service",
            )
            conf = attic.succeed("nix config show")
            assert "http://${atticIP}:8080/cakeos" in conf and public_key in conf, conf

        with subtest("The appliance substitutes from its own cache, signature checked"):
            attic.fail(f"test -e {first}")
            attic.succeed(f"nix-store --realise {first}")
            attic.succeed(f"grep -q first {first}")

        with subtest("Litestream: the database restores from the bucket"):
            attic.wait_until_succeeds(
                "set -a; . /var/lib/cakeos-attic/secrets.env; set +a; rm -f /tmp/restored.db; "
                "litestream restore -config /run/cakeos-attic/litestream.yml -o /tmp/restored.db "
                "/var/lib/cakeos-attic/atticd/server.db",
                timeout=180,
            )
            assert "cakeos" in attic.succeed("sqlite3 /tmp/restored.db 'select name from cache'")
            # Restart=always would hide a crash loop.
            restarts = attic.succeed("systemctl show -P NRestarts litestream.service atticd.service").split()
            assert restarts == ["0", "0"], restarts

        with subtest("A reboot keeps all of it, nix.conf included"):
            second = payload("second")
            proxy.succeed(f"attic push cakeos {second}")
            attic.shutdown()
            attic.start()
            attic.wait_for_unit("atticd.service")
            attic.wait_for_open_port(8080)
            attic.wait_for_unit("litestream.service")
            attic.succeed(f"nix-store --realise {second}")

        with subtest("Kiosk: cage on tty1 as attic-kiosk, the client up"):
            attic.wait_for_unit("cage-tty1.service")
            attic.wait_until_succeeds("pgrep -u attic-kiosk -x foot")
            attic.succeed("pgrep -u attic-kiosk cage")
            # The kernel's video= mode is the one cage drives the output with. (pam_systemd
            # moves cage into the user's session scope, so its log is by tag, not by unit.)
            attic.succeed("journalctl -b -t cage | grep -q 'Modesetting with 1280x800'")
            attic.sleep(10)
            attic.screenshot("kiosk")
    '';
}