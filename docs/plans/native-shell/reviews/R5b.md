# R5b: N23 PaddleOCR screen translator and R5 #16 fix (hecate #33)

- **Reviewed**: hecate `native/paddle-ocr` @ `842ae28` (PR #33: `096f7d4` R5 #16, `c46feca` hecate-ocr, `842ae28` shell
  switch) against `feat/native-shell` @ `3c208cb`: 21 files, +2140 −230 (`crates/hecate-ocr`, the translator, region
  and launcher panels, `nix/{ocr,ocr-models,common,shell-package}.nix`, `flake.nix`, docs). Hand-back
  `handbacks/N23.md`, `results/N23.md`, the N23 line in `decisions.md`, the samples in project files
  `native-shell/paddle-ocr/`.
- **Reviewer**: a fresh agent that wrote none of this code
- **Date**: 2026-12-10

## Findings

Paths are in hecate unless they say otherwise.

| # | Severity | Where | Finding | Blocking | Fixed in |
| --- | --- | --- | --- | --- | --- |
| 1 | medium | `crates/hecate-ocr/src/lib.rs:187-255` (`read`: the first pass uses only the chosen script's recognizer); `crates/hecate-shell/src/panels/region/mod.rs:534`, `:670-680` (`source_language`) | **A set source language reads every other script on the screen worse, with scores high enough that nothing re-reads it, and the region tool's plain OCR (copy) follows that setting too.** With `--lang` set to a fallback script, the whole first pass runs on that script's v5 recognizer, and a line counts as weak only below 0.5 or with too few letters. Checked on the N23 samples: `sample-ko.png --lang ko` reads "Сегодня в Москве идёт снег." as `CeroAHA B MocKBe NgT CHer.` (0.853, auto reads it exactly); `sample-mixed.png --lang hi` and `--lang th` turn a Japanese line into `+y7-T-y/1-5h≠L` (0.524) and `*±7 71 )L&# < X  > 1$ZH&1EL Lt−o` (0.523); `ar`, `hi` and `th` drop the accent in "Übersetzung", and `th` loses the 設定 tab and merges two UI rows. For the translator this is mostly the user's choice (it translates from that language anyway). For the region tool's **OCR** action it is not: a user who set the translator to Korean copies wrong text from any Japanese, Russian or German region. **Fix**: have the region OCR (copy) pass `auto` and keep the source language only for its Translate action; and/or in `read`, when `script != General`, also read the lines with the general model and keep the better score per line (one more recognizer pass, the same crops). Owner: N23. | no | open |
| 2 | low | `crates/hecate-ocr/src/lib.rs:94-105` (`of_language`), `docs/shell.md:140-146` | Scripts outside the six model families (Hebrew, Georgian, Armenian, Tamil, Telugu, Bengali, …) now read as noise or nothing, with no hint; tesseract had `heb` and others in the old `tesseract_code` table. `decisions.md` records the script set, so this is a known trade, but the translator's bar and `docs/shell.md` don't say "these scripts are not read". **Fix**: one sentence in `docs/shell.md`, and, if David wants any of them, the matching PP-OCRv5 recognizer in `nix/ocr-models.nix` plus a `Script` arm. Owner: N23. | no | open |
| 3 | low | `nix/ocr-models.nix:13` | The 13 model files come from a personal GitHub repo's releases (`GreatV/oar-ocr` v0.7.0 / v0.3.0), not PaddlePaddle's own downloads. The hashes pin the bytes, and the files are in every hecate system's closure, so CI pushes them to the Attic cache; the risk is only a fresh build without the cache after those releases are deleted. The hand-back checked the v6 recognizer against the official tarball; the other 12 files are not checked against an official source. **Fix** (optional): a comment naming the official source of each file, or fetch the official tarballs where they exist. Owner: N23. | no | open |

## Checked and fine

- **R5 #16 (`file://` / `http(s)://`)**: checked against the real translate-shell 0.9.7.1 from hecate's locked nixpkgs
  under `strace`. Its test is a case-sensitive prefix match (`startsWithAny`, `.trans-wrapped:74`, `:4219-4223`).
  `trans … -- "file:///tmp/rv/secret"` opens the file and sends its contents to Google (printed `TOP SECRET`);
  `-- " file:///tmp/rv/secret"` never opens it (0 `openat`) and translates the text. `https://…` runs `$BROWSER`,
  `" https://…"` does not. `starts_with_scheme` covers every text trans would match (and more: any RFC 3986
  scheme), and the three callers (launcher `tr`, translator paragraphs, region Translate) all go through
  `translate_argv`. Upper-case `FILE://` and text with a leading space were already safe. `--` from R5 #4 is kept.
- **No downloads, build or run time**: `Cargo.lock` gains 126 packages and no HTTP client at all (no `ureq`,
  `reqwest`, `hf-hub`, `rustls`, `native-tls`), so `ort-sys` cannot fetch a runtime; `ORT_LIB_LOCATION` +
  `ORT_PREFER_DYNAMIC_LINK` link nixpkgs' onnxruntime 1.27.1. Models are fixed-output `fetchurl`s, baked in with
  `option_env!("HECATE_OCR_MODELS")`. The store-built binary reads all four samples with `env -i unshare -rn`
  (empty environment, no network). The lock bumps no existing crate (only added versions).
- **Closure**: `hecate-ocr` 346 MiB (onnxruntime 57, openvino-lib 142, models ~74, protobuf 14, glibc 36);
  `hecate-shell` 1921 MiB, the hand-back's number. tesseract and leptonica are gone from the shell's closure;
  `rg -i tesseract` finds nothing left in hecate, and cakeos `feat/native-shell` never named it.
- **Speed** (4-core cloud CPU, idle, 1080p, process start to exit): mixed 0.60 s, ja 0.49 s, game 0.41 s, ko 1.05 s
  (the five-recognizer fallback, as the hand-back says).
- **Accuracy with `auto`**: mixed, ja and ko samples read as in `results/N23.md` (Korean and Russian exact,
  accents kept, CJK lines joined with no space).
- **Robustness**: a 1×1 and a 4000×2 PNG give empty output, exit 0; a non-image or empty stdin exits 1 with
  `hecate-ocr: The image format could not be determined`, which the translator shows as its error. The crop maths
  (`lib.rs:219-222`) can't underflow (only reached with at least one box in a non-empty image). The region script
  keeps `pipefail` and the exit status through the `rm`; `--lang` is quoted with `q`.
- **Nix**: `nix flake check --no-build` passes (its crane `name` placeholder warning is already on
  `feat/native-shell`). Built here: `hecate-ocr`, `hecate-shell`, checks `test`, `clippy`, `fmt`, all green;
  tests 466 shell, 379 compositor, 9 hecate-ocr, the rest as before. hecate-ocr has its own crane deps build, so
  the compositor and shell builds don't wait for onnxruntime's bindings. VM checks not run (no KVM).
- **Translator TSV parsing**: `splitn(6, '\t')` keeps tabs out of the text (hecate-ocr writes them as spaces),
  lines without letters or digits and junk lines are dropped; old-run answers still ignored (test kept).

## Summary for David

No blocking findings: #33 can merge into `feat/native-shell`. The `file://` fix works against the real `trans` (the file is never opened), nothing is downloaded at run or build time, and the shell closure drops 2653 → 1921 MiB.
Not blocking: with a source language set, the region tool's plain OCR copy reads other scripts wrongly (#1); unsupported scripts like Hebrew aren't flagged (#2); models come from a personal mirror, hash-pinned and cached (#3).
