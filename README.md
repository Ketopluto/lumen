# Lumen

A lightweight live wallpaper app for **Windows, macOS and Linux**. Browse 600,000+ wallpapers,
anime art, and live video wallpapers, and set any of them in one click. Live wallpapers play
behind your desktop icons.

## Install

Download from the [latest release](https://github.com/Ketopluto/lumen/releases/latest). The
filenames below carry the version, so `4.3.1` in them is whatever the latest release is.

**Windows 10/11 (64-bit)** — run `Lumen_4.3.1_x64-setup.exe`. It installs for your user only, no
admin needed, and adds Start menu and desktop shortcuts. Prefer no installer? Take
`Lumen_4.3.1_x64_portable.exe` and run it directly. If Windows says "Windows protected your PC",
click **More info** → **Run anyway**: Lumen isn't code-signed, so SmartScreen doesn't recognise
it. WebView2 is already part of Windows 11; on older builds the installer adds it.

**macOS 11 or newer** — take `Lumen_4.3.1_aarch64.dmg` on Apple Silicon or `Lumen_4.3.1_x64.dmg`
on Intel, and drag Lumen to Applications. The build isn't notarised, so macOS will call it
damaged. Clear the quarantine flag once, in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/Lumen.app
```

**Linux** — `.deb` for Debian, Ubuntu and Mint, `.rpm` for Fedora and openSUSE, or the AppImage
anywhere else (`chmod +x` it first). Live wallpapers need GStreamer codecs; the AppImage carries
its own, and for the packages install `gstreamer1.0-plugins-good` and `gstreamer1.0-libav`
(`gstreamer1-plugins-good`, `gstreamer1-libav` on Fedora). On Wayland, live wallpapers also need
`gtk-layer-shell` — Lumen tells you if it's missing.

**Updates.** Lumen checks GitHub a few seconds after it starts. On Windows it downloads the new
installer, installs it, restarts itself, and confirms on the next launch that the version really
changed. On macOS and Linux it tells you a release is out and leaves the download to you.

## What works where

| Platform | Live wallpapers | Auto-pause | Start on login |
|---|---|---|---|
| Windows 10 / 11 | yes, all monitors | fullscreen + battery | yes |
| Linux, any X11 desktop | yes, all monitors | fullscreen + battery | yes |
| Wayland: sway, Hyprland, KDE Plasma | yes, one per output | battery only | yes |
| Wayland: GNOME | **no** — still images only | battery only | yes |
| macOS 11+ (Apple Silicon / Intel) | **beta**, one per display | fullscreen + battery | yes |

Two limits worth knowing before you download:

- **GNOME on Wayland can't do live wallpapers.** Its compositor deliberately offers no way for an
  app to draw on the desktop, and there's no workaround. Still wallpapers work normally. If you
  want live ones on GNOME, log out and pick **GNOME on Xorg** at the login screen.
- **macOS support is beta.** It's written and it compiles, but it has never run on a real Mac —
  I don't own one. Please open an issue with what you see, working or not.

Fullscreen auto-pause needs to inspect other windows, which Wayland has no protocol for, so that
toggle is disabled there. Lumen shows the reason for anything it can't do on your system rather
than offering a switch that does nothing.

## Features

- **Huge free library, no keys needed**: Wallhaven (600k+ wallpapers, sorted by top, trending,
  newest, random, or most favorited), 110k+ anime wallpapers from its anime category, Safebooru
  (2.3 million stills at 1600px or wider), Konachan, Openverse (openly licensed photography from
  Flickr, Wikimedia and museums), Wikimedia Commons featured photos, NASA space imagery, and
  Bing's daily photos
- **Safe for a shared screen**: every anime source is asked for its site's all-ages rating, and
  the tags are read as well — swimsuit, lingerie and the rest are dropped before the grid sees
  them. Sources whose safest tier isn't safe aren't offered at all, however large they are.
- **A wallpaper per monitor**: give each screen its own still image or live wallpaper, or one
  everywhere. The sidebar draws your monitors to scale, each showing what is actually on it, so
  picking the right screen needs no guessing. The same wallpaper on every monitor still costs a
  single video decoding — only a genuine mix pays for one per screen.
- **Live wallpapers**: videos and GIFs play behind your desktop icons, including about 2,600
  animated anime wallpapers from Safebooru and Konachan and thousands of free Wikimedia time-lapses
- **Stays on**: starts with your session, lives in the tray (menu bar on macOS), and brings the
  live wallpaper back by itself if the desktop restarts or your display setup changes. It pauses
  while a fullscreen game is running, and on battery if you ask it to.
- **Your own files**: browse local folders with cached thumbnails, or open any image or video with
  `lumen <file>`
- **Favorites and collections**, **history**, and **slideshows** from favorites, a collection, or
  a folder
- **Optional sources**: add a free Unsplash or Pexels key in Settings for their photos, plus
  Pexels videos
- Sources you can't play are hidden: Lumen asks the webview which codecs it has instead of
  handing you a black desktop
- **Updates itself** on Windows, and says so in the log only when the version really changed
- Closing the window unloads the interface; only the tray icon and the wallpaper keep running

## Develop

Prerequisites: Node 22+ and stable Rust, plus the [Tauri 2 system
dependencies](https://tauri.app/start/prerequisites/) for your OS — WebView2 on Windows (already
there on 10/11), Xcode command line tools on macOS, and on Debian/Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf build-essential curl wget file libxdo-dev libssl-dev
```

```bash
npm install
npm run tauri dev
```

To test without touching your real favorites and history, set `LUMEN_DATA_DIR` to a scratch folder
first.

Everything platform-specific lives in `src-tauri/src/services/desktop/`: one module per backend,
selected at compile time, with the shared contract and the two rules that keep it honest
documented in `mod.rs`. The rest of the app never uses `#[cfg]` — it asks `capabilities()`.

## Build

```bash
npm run tauri build
```

Bundles land in `src-tauri/target/release/bundle/`. Each OS builds its own targets: NSIS on
Windows, `.app` and `.dmg` on macOS, `.deb`, `.rpm` and AppImage on Linux — configured in
`src-tauri/tauri.{windows,macos,linux}.conf.json`. Releases are built by
[`.github/workflows/release.yml`](.github/workflows/release.yml) when a `v*` tag is pushed.

## Tests

```bash
cd src-tauri && cargo test
```

There is also a live check that the wallpaper surface really lands on the desktop:

```bash
lumen --selftest
```

It creates one surface, attaches it, and prints what the platform says about it — the parent
window class on Windows, the window level and mouse transparency on macOS, the GDK type hint on
X11, whether it became a layer surface on Wayland. Exit `0` placed, `1` misplaced, `2` nothing to
test here.

CI compiles the platform backends with `clippy -D warnings` and runs that selftest (under `xvfb`
on Linux) on every push — that's what keeps the two backends I can't run by hand from rotting.
Windows and Linux run on every push; macOS runs on every release tag and on demand from the
Actions tab, because its runners are scarce enough that the job sometimes never gets a machine,
and a job that is never scheduled fails the run however good the commit.

## Contributing

Pull requests are welcome, including a first one. [CONTRIBUTING.md](CONTRIBUTING.md) has the
setup, the four commands CI will run against your branch, the two rules the desktop code lives
by, and a walkthrough of the most common change — adding a wallpaper source, which is four small
edits and four questions the source has to answer first.

Bugs and ideas go in [issues](https://github.com/Ketopluto/lumen/issues). For anything
platform-specific, the output of `lumen --selftest` and `lumen --netcheck` says more than a
screenshot can; the bug form asks for them where they help.

## Contributors

- **[Ketopluto](https://github.com/Ketopluto)** — author and maintainer. Earlier commits appear
  under two other git names from the same account.

Send a pull request and your name belongs on this list.

## License

MIT
