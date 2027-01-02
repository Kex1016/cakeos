# atticd and Litestream, both configured from /run/cakeos-attic and fed secrets.env as their
# environment (the variable names are the ones they read themselves: AWS_*,
# ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64). Not the nixpkgs atticd/litestream modules: those
# bake the config into the store, and here it changes at runtime.
#
# Both run as the static user atticd: Litestream has to write next to the database (its
# -litestream directory and the WAL), so it shares atticd's user rather than a DynamicUser.
{
    config,
    lib,
    pkgs,
    ...
}:
let
    cfg = config.cakeos.attic;
    secrets = "${cfg.stateDir}/secrets.env";
    atticdConfig = "${cfg.runDir}/atticd.toml";
    litestreamConfig = "${cfg.runDir}/litestream.yml";
    dbDir = "${cfg.stateDir}/atticd";

    hardening = {
        CapabilityBoundingSet = [ "" ];
        DeviceAllow = "";
        DevicePolicy = "closed";
        LockPersonality = true;
        NoNewPrivileges = true;
        PrivateDevices = true;
        PrivateTmp = true;
        ProcSubset = "pid";
        ProtectClock = true;
        ProtectControlGroups = true;
        ProtectHome = true;
        ProtectHostname = true;
        ProtectKernelLogs = true;
        ProtectKernelModules = true;
        ProtectKernelTunables = true;
        ProtectProc = "invisible";
        ProtectSystem = "strict";
        ReadWritePaths = [ dbDir ];
        RemoveIPC = true;
        RestrictAddressFamilies = [
            "AF_INET"
            "AF_INET6"
            "AF_UNIX"
        ];
        RestrictNamespaces = true;
        RestrictRealtime = true;
        RestrictSUIDSGID = true;
        SystemCallArchitectures = "native";
        SystemCallFilter = [
            "@system-service"
            "~@resources"
            "~@privileged"
        ];
        UMask = "0077";
    };

    # Like the nixpkgs module's wrapper, but against the runtime config. cakeos-attic-ctl
    # makes tokens with it (atticd-atticadm make-token ...); so can root over SSH.
    atticadm = pkgs.writeShellScriptBin "atticd-atticadm" ''
        exec ${pkgs.systemd}/bin/systemd-run \
            --quiet --pipe --wait --collect \
            --service-type=exec \
            --property=EnvironmentFile=${secrets} \
            --property=User=atticd \
            --property=Group=atticd \
            --working-directory=/ \
            -- ${pkgs.attic-server}/bin/atticadm -f ${atticdConfig} "$@"
    '';

    # Every chunk and NAR upload first looks its hash up. atticd's own indexes on
    # (state, holders_count) tie with the ones on the hash in SQLite's planner, which then picks
    # the wrong one and reads every valid row. atticd has a single SQLite connection, so with a
    # full cache uploads crawl and requests fail with "Connection pool timed out". An index that
    # covers the whole lookup always wins, with or without ANALYZE statistics.
    lookupIndexes = pkgs.writeText "atticd-lookup-indexes.sql" ''
        CREATE INDEX IF NOT EXISTS "idx-cakeos-chunk-lookup" ON "chunk" ("chunk_hash", "state", "compression");
        CREATE INDEX IF NOT EXISTS "idx-cakeos-nar-lookup" ON "nar" ("nar_hash", "state");
    '';
    addLookupIndexes = pkgs.writeShellScript "atticd-lookup-indexes" ''
        exec ${lib.getExe pkgs.sqlite} -safe -bail -cmd ".timeout 30000" ${dbDir}/server.db < ${lookupIndexes}
    '';
in
{
    users.users.atticd = {
        isSystemUser = true;
        group = "atticd";
        home = dbDir;
        description = "atticd and Litestream";
    };
    users.groups.atticd = { };

    systemd.services.atticd = {
        description = "Attic binary cache server";
        wantedBy = [ "multi-user.target" ];
        requires = [ "cakeos-attic-render.service" ];
        wants = [ "network-online.target" ];
        after = [
            "cakeos-attic-render.service"
            "cakeos-attic-firewall.service"
            "network-online.target"
        ];
        unitConfig.ConditionPathExists = atticdConfig;
        serviceConfig = hardening // {
            # The migrations make the tables on the first start, so the indexes can go on them.
            # A cache without the indexes is slow but works: their failure doesn't stop atticd.
            ExecStartPre = [
                "${lib.getExe pkgs.attic-server} -f ${atticdConfig} --mode db-migrations"
                "-${addLookupIndexes}"
            ];
            # Building the indexes on a large database takes a while, once.
            TimeoutStartSec = "15min";
            ExecStart = "${lib.getExe pkgs.attic-server} -f ${atticdConfig} --mode monolithic";
            EnvironmentFile = secrets;
            # Applied after EnvironmentFile: atticd needs the S3 pair and its token key only.
            UnsetEnvironment = [ "DISCORD_WEBHOOK_URL" ];
            User = "atticd";
            Group = "atticd";
            Restart = "on-failure";
            # Comes back whenever its storage does, asking less often the longer it is gone.
            RestartSec = 10;
            RestartSteps = 5;
            RestartMaxDelaySec = 300;
            MemoryDenyWriteExecute = true;
            PrivateUsers = true;
        };
    };

    # Off when backups are off: the render leaves no litestream.yml then, and ctl stops the
    # unit when the setting changes.
    systemd.services.litestream = {
        description = "Litestream replication of the atticd database";
        wantedBy = [ "multi-user.target" ];
        requires = [ "cakeos-attic-render.service" ];
        wants = [ "network-online.target" ];
        # After atticd, which creates the database on its first start.
        after = [
            "cakeos-attic-render.service"
            "network-online.target"
            "atticd.service"
        ];
        unitConfig.ConditionPathExists = litestreamConfig;
        serviceConfig = hardening // {
            ExecStart = "${lib.getExe pkgs.litestream} replicate -config ${litestreamConfig}";
            # Litestream chowns its -litestream directory to the database's owner (the same
            # user here, but the call still has to be allowed).
            SystemCallFilter = hardening.SystemCallFilter ++ [ "@chown" ];
            EnvironmentFile = secrets;
            # Applied after EnvironmentFile: Litestream needs the S3 pair only, not the token
            # signing key or the webhook.
            UnsetEnvironment = [
                "ATTIC_SERVER_TOKEN_RS256_SECRET_BASE64"
                "DISCORD_WEBHOOK_URL"
            ];
            User = "atticd";
            Group = "atticd";
            Restart = "always";
            RestartSec = 10;
            RestartSteps = 5;
            RestartMaxDelaySec = 300;
            PrivateUsers = true;
        };
    };

    environment.systemPackages = [
        atticadm
        pkgs.litestream
    ];
}