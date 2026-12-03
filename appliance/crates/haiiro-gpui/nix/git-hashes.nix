# cargoLock.outputHashes for the git dependencies Zed's gpui pulls in (one per repository).
# Every package built from appliance/Cargo.lock needs these, whether or not it uses gpui:
# the lock file is the workspace's, and Nix vendors all of it.
{
  "collections-0.1.0" = "sha256-exlXazwzBTm367MS1qMWCKazE6yZKGdt2LWhDvWeVaU="; # zed v1.30.2
  "naga-30.0.0" = "sha256-OqPeK1cr3OSZgIl+F3GMuXWz31PxFoOO0u4INN9GmgM="; # gfx-rs/wgpu cddb2f5
  "oo7-0.6.0" = "sha256-QXblWsnq+graWOSW0iA8pUzpwizDLi/kOSWDdSQVZ/0=";
  "zed-font-kit-0.14.1-zed" = "sha256-KXygi0olNQi5yM8eaJVykNDtbPMDjT+cWPBF8UrtXR4=";
  "zed-scap-0.0.8-zed" = "sha256-WVcjceVESUhPKL9z/1y+l/vmtHRJS4EecaMOaVN686o=";
}
