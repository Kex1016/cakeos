{ lib, pkgs, ... }:

# The prompt looks at every folder the shell enters, and `git status` runs the filters a folder
# names. starship's own git library does that inside starship, where nothing can stop it, so it
# is told to run git instead, and it gets a git that starts nothing of the folder's.
let
  promptGit = pkgs.writeShellApplication {
    name = "git";
    text = ''
      GIT=${pkgs.git}/bin/git
      FALSE=${pkgs.coreutils}/bin/false
    '' + builtins.readFile ./completion-git.sh;
  };
  # Its git stands in front of the one that can be found, never where there is none. `starship
  # init` writes the path of the starship it finds first into the shell's prompt: this one.
  starship = pkgs.symlinkJoin {
    name = "starship-${pkgs.starship.version}";
    inherit (pkgs.starship) version meta;
    paths = [ pkgs.starship ];
    nativeBuildInputs = [ pkgs.makeWrapper ];
    postBuild = ''
      wrapProgram $out/bin/starship --run ${lib.escapeShellArg ''
        if command -v git >/dev/null; then PATH=${promptGit}/bin:$PATH; fi
      ''} --prefix PATH : $out/bin
    '';
  };
in
{
  programs.starship = {
    package = starship;
    # Also what git_metrics follows, should it be turned on.
    settings.git_status.use_git_executable = true;
  };
}
