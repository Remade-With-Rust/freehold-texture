[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)
[![release](https://img.shields.io/github/v/tag/Remade-With-Rust/freehold-texture)](https://github.com/Remade-With-Rust/freehold-texture/tags)
[![pure Rust](https://img.shields.io/badge/pure-Rust-b7410e.svg)](#release-status)
[![remade with rust](https://img.shields.io/badge/remade--with--rust-portfolio-orange.svg)](https://github.com/remade-with-rust)

### In The Wild
> [MATA Network](https://mata.network) ships Freehold Texture as part of its default creative toolkit, providing sovereign resources in a distributed cloud.

Freehold tools run locally and keep files on the user's machine: no account and no upload. Freehold Texture runs as a desktop app, and an agent can drive it over its CLI and its MCP server.

MATA builds Freehold into its tooling. **Download:** Windows and Apple silicon Mac builds, with SHA-256 checksums, are on [mata.network/freehold/#texture](https://mata.network/freehold/#texture) and on this repo's [Releases](https://github.com/Remade-With-Rust/freehold-texture/releases) page.

# Freehold Texture

## 3D texture painting for game and product assets.

Freehold Texture paints PBR maps onto a mesh. It is written in pure Rust. It saves `.free-texture` and exports maps as PNG, JPEG, TGA, TIFF or EXR with presets, plus MaterialX, glTF/GLB, USD/USDZ and OBJ.

## On Remade With Rust crates

Round -3 moved Texture's JPEG decoder to strict `rusty_jpeg` 0.4.14, as Material did. The gate linked the old and new picture code into one program and ran 2,394 JPEGs through four calls. No file opens in old and fails in new; no panic. **The trade-offs are in the table too.**

| component | replaced | gated on | result | trade-off |
|---|---|---|---|---|
| `rusty_jpeg` 0.4.14 (strict) | rusty_jpeg 0.4.7 | 2,394 JPEGs; encoder on 412 pictures | clean and cut files identical or failing in both; 8-bit arithmetic JPEGs open. Encoder at q95 (Texture's export): 410 of 412 byte-identical, PSNR never lower | **damaged JPEGs stay on the zune-jpeg fallback.** 80 files with garbage before the scan and 48 bit-flipped files that 0.4.7 decoded without noticing now go there (1-5 levels apart at 64 px and up, up to 115 on smaller pictures). 12-bit JPEGs stay refused. At q75 (no caller in the app) the worst encode is -0.85 dB on a 4 × 4 picture |

## Release status

- **Early preview:** expect rough edges and keep copies of important files. Release builds are not code-signed yet, so Windows SmartScreen and macOS Gatekeeper warn on first launch.
- **Permissive licence:** MIT OR Apache-2.0.
- **Pure Rust:** the app, its CLI and every house crate in the table are written in Rust.
- **Signed releases:** every release is a signed `freehold-texture-*` tag. This one is `freehold-texture-v0.6.1-3`.
- **Built and tested:** `build-freehold -Test` on the tag's commit: 1,185 passed, 0 failed, 44 ignored.
- **Binary scan:** `scan-binary` found no third-party brand names or links in either program.
- **Supply chain:** `cargo audit` on round -2: 606 crates, 0 vulnerabilities, 5 allowed warnings. `cargo deny` advisories, bans, licences and sources: ok.
- **Gated before it moved:** before each crate move, the old build and the new one ran side by side on the same files. Anything the new crate lost is in the table above, with the fallback that was kept or the reason none was.

## Drive it from an agent

Every Freehold CLI has the same shape:

```sh
freehold-texture-cli commands [FILTER]            # every command, its id and its parameters
freehold-texture-cli describe <command-id>        # one command's full parameter schema
freehold-texture-cli run --in crate.free-texture --cmd '<command-id>={...}'
freehold-texture-cli script steps.jsonl --in crate.free-texture --save crate.free-texture
freehold-texture-cli mcp                          # MCP server on stdio, headless
```

Commands are the API: the menu items are thin wrappers over the same command ids. Read `commands` first rather than guessing ids. A headless session's work is lost when the process exits unless you save.

**MCP.** `freehold-texture-cli mcp` serves Texture's commands on stdio, headless by default. `mcp --bridge <port> --token …` connects to the running app's loopback port only. Menu items an agent invokes pass the same command policy as `command_run` (earlier builds let a refused `file.*` menu id run). The server is named `freehold-texture`.

## Build from a tag

Build from the latest `freehold-*` tag. Its `Cargo.toml` takes the craft-libs crates from folders beside it (the `[patch."https://github.com/storytold/craft-libs"]` section, and `[patch.crates-io]` for vendored crates): `../craft-libs-6e03f65` (tag `freehold-craft-libs-6e03f65-1`). Each is a tag of [freehold-craft-libs](https://github.com/Remade-With-Rust/freehold-craft-libs); check them out beside the tool before you build.

```sh
git clone https://github.com/Remade-With-Rust/freehold-texture
git -C freehold-texture checkout freehold-texture-v0.6.1-3
git clone https://github.com/Remade-With-Rust/freehold-craft-libs craft-libs-6e03f65
git -C craft-libs-6e03f65 checkout freehold-craft-libs-6e03f65-1
cd freehold-texture
cargo build --release --locked
```

Official releases also set the optional `CRAFT_FONTS_DIR` build input to a craft-fonts checkout; NOTICE lists the fonts that embeds. LICENSE-MIT, LICENSE-APACHE and NOTICE are on the tag.

## The Remade With Rust ecosystem

<!-- ORG BOILERPLATE — keep identical across repos -->

**Remade With Rust** is an initiative by **[Mata Network](https://www.mata.network/)**
to rebuild essential C and C++ tools in Rust — for the memory safety, the
predictable performance, and the freedom of a permissive license. Each project
keeps the wire protocols and file formats people already use, in Rust code
you can depend on.

We build the core in the open, test it against real files, and open-source it
so the community can extend it. No copyleft. No surprises. Just the tools we rely on, made faster and
safer.

| Project | What it is |
|---|---|
| 🎬 **[remade_ffmpeg_rs](https://github.com/Remade-With-Rust/remade_ffmpeg_rs)** | **Our FFmpeg alternative.** Drop-in `ffmpeg` and `ffprobe` binaries — demux → decode → filter → encode → mux, rebuilt as composable Rust crates with **zero GPL/LGPL**. Apache-2.0. `rusty_h264` is its H.264 codec. |
| 🧠 **[FFAI](https://github.com/Remade-With-Rust/FFAI)** | **Our sister project: media *for* AI.** "The AI media toolkit, remade with rust." Embedded ASR + TTS (**Mercury**), OCR (**Carmenta**) and vision-language captioning (**Argus**) behind an ffmpeg-style, swap-by-name architecture — no Python, no CUDA. MIT OR Apache-2.0. |
| 🌐 **[Mata Network](https://www.mata.network/)** | **The home page.** *"Stop sacrificing your privacy for convenience."* Sovereign, self-hostable privacy infrastructure — wallet & identity, password manager, contact manager, and a browser extension that stops information leaking as you browse. Remade With Rust is its open-source arm. |

→ All projects: **[github.com/Remade-With-Rust](https://github.com/Remade-With-Rust)**

<!-- /ORG BOILERPLATE -->

## License

MIT OR Apache-2.0, at your option ([LICENSE-MIT](https://github.com/Remade-With-Rust/freehold-texture/blob/freehold-texture-v0.6.1-3/LICENSE-MIT), [LICENSE-APACHE](https://github.com/Remade-With-Rust/freehold-texture/blob/freehold-texture-v0.6.1-3/LICENSE-APACHE)).

Copyright notices for all code in this app, including code it builds on, are kept unchanged in the licence files and [NOTICE](https://github.com/Remade-With-Rust/freehold-texture/blob/freehold-texture-v0.6.1-3/NOTICE) on every release tag. Other projects' names and logos were removed from this build.

Third-party material bundled with the program is listed in [NOTICE](NOTICE), with the per-item list in ATTRIBUTION.md. The licence files are on the tag.

## About Mata Network

Freehold Texture is part of the [remade-with-rust](https://github.com/remade-with-rust)
portfolio from [Mata Network](https://www.mata.network/): the default creative
toolkit for MATA's sovereign, distributed cloud.
