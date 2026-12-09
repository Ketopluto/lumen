# Contributing to Lumen

Pull requests are welcome, including your first one. This file is the short version of what the
code expects; the long version is in the comments, which are written for exactly this purpose.

## Getting it running

Node 22+ and stable Rust, plus the [Tauri 2 system
dependencies](https://tauri.app/start/prerequisites/) for your OS.

```bash
npm install
npm run tauri dev
```

Set `LUMEN_DATA_DIR` to a scratch folder first and the app keeps its database, logs, thumbnails
and staged wallpapers there instead of in your real profile — worth doing, because a live
wallpaper is a real wallpaper and development will change your desktop.

## Before you open a pull request

```bash
npm run build                                   # tsc, so type errors fail here
cargo fmt --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

CI runs all four on Windows and Linux for every push, and macOS on release tags or on demand from
the Actions tab. Warnings are errors; a PR that does not compile clean will not go green.

If you touched anything that puts a window on the desktop, also run:

```bash
cargo run --manifest-path src-tauri/Cargo.toml -- --selftest
```

It places a real surface, asks the platform where it ended up, and prints the answer. Exit `0`
placed, `1` misplaced, `2` nothing to test here.

## The two rules the desktop code has

Both are in `src-tauri/src/services/desktop/mod.rs`, and both exist because breaking them cost a
day each.

1. **`attach` owns visibility.** Live wallpaper windows are built invisible, and only `attach`
   reveals them, each backend in its own way. Calling `WebviewWindow::show()` on a live surface
   re-applies Tauri's window styles on Windows and drops `WS_CHILD`, which detaches the wallpaper
   from the desktop. CI greps for `.show()` in `wallpaper_engine.rs` and fails if it reappears.
2. **Every backend exposes the same signatures.** `_CONTRACT` in that file is a compile-time list
   of them, so a backend that drifts fails the build on every platform rather than only on
   someone else's machine.

The rest of the app never uses `#[cfg]`. It asks `capabilities()` and adapts, so that a platform
that cannot do something says why instead of offering a switch that does nothing.

## Adding a wallpaper source

This is the most common change, and it is mostly mechanical:

1. A module in `src-tauri/src/services/` that returns `SearchResult`. If the site runs Moebooru
   (Konachan, and others like it), add a `Board` constant to `moebooru.rs` instead — the whole
   service is shared.
2. An arm in `search()` in `src-tauri/src/commands/sources.rs`, keyed by the id the UI sends.
3. An entry in `ALL_CATEGORIES` in `src/pages/Browse/BrowsePage.tsx`, and a label in
   `SOURCE_LABELS` in `src/api.ts` so history and the preview name it properly.
4. A `#[ignore]`d test in your module that hits the real API. They are excluded from the default
   run so that someone else's bad afternoon does not fail CI, and run with
   `cargo test -- --ignored`.

Four things a source has to clear before it is worth adding, each learned the hard way:

- **Its images must load in a webview.** Danbooru's API is excellent and its CDN answers anything
  that is not a browser with a Cloudflare challenge, so every thumbnail and every download is a
  403. It was added and removed inside one release. Check an image URL, not just the API.
- **Its safest rating must actually be safe.** yande.re's `rating:safe` includes lingerie and
  swimsuit art. Lumen filters tags as well (`services/booru.rs`), but a source that needs the
  filter to do all the work does not belong here.
- **No API key if it can be helped.** Keyed sources are supported — Unsplash and Pexels are in
  Settings — but a source that works out of the box is worth more than a bigger one that does not.
- **Thumbnails, not samples.** Ask the API for its smallest usable preview. Forty 1500px samples
  to fill one screen of 300px cards is thirty megabytes of someone's connection.

## Style

Code is formatted by `cargo fmt` and conventional TypeScript; there is no separate style guide to
read. Comments are the exception worth naming: this codebase explains *why* in prose, in full
sentences, where the reason is not obvious from the code. If a line looks strange and the reason
is a platform bug, a protocol quirk or a mistake someone already made, write that down.

Commit subjects are a prefix and a plain claim about what changed — `fix: the preview opens where
you are looking`, not `fix: update ImagePreview.tsx`. The body says what was wrong and why the fix
is the right one, which is also what the pull request description needs.

## Reporting a bug

Open an issue. For anything platform-specific, the output of these two says more than a
screenshot can:

```bash
lumen --selftest     # where the wallpaper surface actually landed
lumen --netcheck     # whether the sources are reachable, and what TLS thinks
```

On Windows the app also writes `%APPDATA%\Lumen\last-start.txt` on every launch and keeps a log
beside it in `lumen.log`; on Linux and macOS both live under `~/.local/share/Lumen` and
`~/Library/Application Support/Lumen`.
