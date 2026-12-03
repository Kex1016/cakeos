# Applied to nixosConfigurations.cakeos (`nix eval --json --apply`): the store paths of every
# package the system installs whose licence does not allow redistribution (IntelliJ IDEA,
# GitKraken, Plexamp, Synology Drive, ...). The cache is public, so push.sh leaves these out;
# they are downloads repacked on the machine, not compiles, so a machine loses nothing.
#
# It walks the packages the system and every Home Manager user install, plus what those
# propagate. A package is left out when any of its licences is neither free nor marked
# redistributable; every output of it is listed.
system:
let
  inherit (builtins)
    any
    attrValues
    concatMap
    filter
    genericClosure
    isAttrs
    isList
    tryEval
    ;

  cfg = system.config;
  hmUsers = attrValues (cfg.home-manager.users or { });

  # Editor extensions are linked into the editor's wrapper rather than installed, so they
  # are listed by hand (one of them, dependi, is unfree).
  extensions =
    u:
    concatMap
      (
        editor:
        concatMap (profile: profile.extensions or [ ]) (
          attrValues ((u.programs.${editor} or { }).profiles or { })
        )
      )
      [
        "vscode"
        "vscodium"
      ];

  roots =
    cfg.environment.systemPackages
    ++ (cfg.fonts.packages or [ ])
    ++ concatMap (u: (u.home.packages or [ ]) ++ (u.fonts.packages or [ ]) ++ extensions u) hmUsers;

  isDrv = p: isAttrs p && (p.type or null) == "derivation";
  safe =
    f: default: x:
    let
      r = tryEval (f x);
    in
    if r.success then r.value else default;
  key = p: safe (p: p.drvPath) "" p;

  propagated =
    p:
    filter isDrv (safe (p: (p.propagatedBuildInputs or [ ]) ++ (p.propagatedUserEnvPkgs or [ ])) [ ] p);

  all = genericClosure {
    startSet = map (p: {
      key = key p;
      pkg = p;
    }) (filter isDrv roots);
    operator =
      item:
      map (p: {
        key = key p;
        pkg = p;
      }) (propagated item.pkg);
  };

  licences =
    p:
    let
      l = safe (p: p.meta.license or [ ]) [ ] p;
    in
    if isList l then l else [ l ];
  restricted = l: isAttrs l && !(l.free or true) && !(l.redistributable or false);
  unredistributable = p: any restricted (licences p);

  outPaths = p: safe (p: map (o: p.${o}.outPath) (p.outputs or [ "out" ])) [ ] p;
in
builtins.sort builtins.lessThan (
  concatMap (i: outPaths i.pkg) (filter (i: unredistributable i.pkg) all)
)
