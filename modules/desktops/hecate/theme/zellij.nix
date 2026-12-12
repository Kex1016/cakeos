{
  lib,
  pkgs,
  osConfig,
  inputs,
  ...
}:

# zellij in haiiro: hecate's fixed theme file, simplified UI (the powerline
# arrows are not in IBM VGA or Unifont) and square pane frames.
let
  theme = "${inputs.hecate}/nix/haiiro/zellij/haiiro.kdl";
  # 0.42 changed the theme format; haiiro.kdl carries both.
  name = if lib.versionAtLeast pkgs.zellij.version "0.42" then "haiiro" else "haiiro-legacy";
in
{
  # The guard lets cakeos merge before the hecate input has the template.
  config = lib.mkIf (osConfig.cakeos.desktop == "hecate" && builtins.pathExists theme) {
    xdg.configFile."zellij/themes/haiiro.kdl".source = theme;
    programs.zellij.settings = {
      theme = name;
      simplified_ui = true;
      show_startup_tips = false;
      show_release_notes = false;
      ui.pane_frames.rounded_corners = false;
    };
  };
}
