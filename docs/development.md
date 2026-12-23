# Developing Rapport

## Layout

```
crates/rapport-core   vault, schema, queries, search, ranking (no GUI; all the unit tests)
src-tauri             thin Tauri 2 command layer + idle auto-lock
src                   React + TypeScript UI (Vite)
dev/mock              in-memory fake backend, to run the UI in a plain browser
e2e                   browser checks against the mock build (Chromium + WebKit in CI)
docs                  design spec, technical notes, JSON format
```

## Prerequisites

Rust (stable), Node 20+, and on Linux:

```sh
sudo apt install libwebkit2gtk-4.1-dev libsoup-3.0-dev librsvg2-dev libssl-dev \
  libayatana-appindicator3-dev libxdo-dev build-essential
```

## Commands

```sh
npm install
npm run tauri dev           # run the app
cargo test -p rapport-core  # core tests
npm run tauri build         # installers in target/release/bundle
npm run mock                # UI only, in a browser, with fake sample data
npm run e2e                 # browser checks against the mock
```

The first build compiles SQLCipher and OpenSSL from source (vendored), so it
takes a few minutes.

## README screenshots

The images in `docs/images` come from the mock build and its sample data:

```sh
npm run build:mock && node scripts/readme-shots.mjs
```

GIFs need `ffmpeg` on the PATH.

## Releases

Running the **Release builds** workflow by hand (Actions tab) builds unsigned installers (universal macOS `.dmg`,
Windows `.msi`/`.exe`, Linux `.deb`/`.rpm`/`.AppImage`) and attaches them to a
draft release, which is public only once you publish it.

## Design

The look ("Nocturne") is specified in [DESIGN.md](DESIGN.md).
