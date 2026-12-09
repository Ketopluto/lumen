<!--
Thanks for this. The checklist is the same thing CI will tell you, only sooner.
-->

## What this changes

<!-- What was wrong, and why this is the right fix. One paragraph is usually enough. -->

## How you know it works

<!--
What you ran or watched, and what it did. For anything touching the wallpaper itself, the output
of `lumen --selftest`. "Tests pass" is not the same as "I saw it work".
-->

## Checklist

- [ ] `npm run build` (this runs `tsc`)
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml`
- [ ] `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings`
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml`
- [ ] Platform-specific code stayed inside `services/desktop/`, and the rest of the app asks
      `capabilities()` instead of using `#[cfg]`
- [ ] If this adds a source: its images load outside a browser, and its safest rating is safe
      (see [CONTRIBUTING.md](https://github.com/Ketopluto/lumen/blob/main/CONTRIBUTING.md))
