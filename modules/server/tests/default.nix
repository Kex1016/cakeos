# `nix build .#wake-mainframe.tests.script`: shellcheck the test files and run tests/run.sh
# against the stubs in the build sandbox.
{
  runCommand,
  bash,
  coreutils,
  gawk,
  gnugrep,
  gnused,
  shellcheck,
}:
runCommand "wake-mainframe-tests"
  {
    nativeBuildInputs = [
      bash
      coreutils
      gawk
      gnugrep
      gnused
      shellcheck
    ];
  }
  ''
    cp -r ${./.} tests
    chmod -R u+w tests
    patchShebangs tests
    shellcheck -x tests/run.sh tests/stubs/*
    bash tests/run.sh ${../wake-mainframe.sh} | tee $out
  ''
