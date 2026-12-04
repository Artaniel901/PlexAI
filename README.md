# PlexAI

<p align="center">
  <img src="crates/app/assets/icons/app/mdm-256.png" alt="PlexAI's logo" width="128">
</p>

<h3 align="center">A free download manager for Windows, built on Mister Download Manager.</h3>

<p align="center">
  <a href="https://github.com/sponsors/Artaniel901"><img src="https://img.shields.io/badge/Support-PlexAI-ea4aaa?style=flat-square&logo=githubsponsors&logoColor=white" alt="Support PlexAI on GitHub Sponsors" height="28"></a>
  <a href="https://github.com/sponsors/anefzaoui"><img src="https://img.shields.io/badge/Support-Mister%20Download%20Manager's%20creator-ea4aaa?style=flat-square&logo=githubsponsors&logoColor=white" alt="Support Mister Download Manager's creator on GitHub Sponsors" height="28"></a>
</p>

Created by [Artaniel901](https://github.com/Artaniel901) ([PlexAI on the portfolio](https://portfolio-artaniel901.vercel.app/#plexai)).

PlexAI started as a small Windows download manager in C#. This version merges it with
[Mister Download Manager](https://github.com/anefzaoui/misterdownloadmanager) (MDM) by
Ahmed Nefzaoui: MDM's Rust engine, windows and every one of its features, with PlexAI's name, look
and its own additions on top. Most of what PlexAI can do comes from MDM, so this repository is a
fork of MDM and keeps its history, licence and credits.

## Screenshots

![PlexAI's main window in its default charcoal and cyan theme, with a list of downloads](docs/images/plexai-main.webp)

![PlexAI's progress window for one download, with its eight connections](docs/images/plexai-progress.webp)

## What PlexAI adds to MDM

- **PlexAI's look:** a charcoal, cyan and emerald theme, the default (View → Theme keeps MDM's
  Classic and the other themes), and PlexAI's shield logo as the app and extension icon.
- **MediaFire links:** a `mediafire.com/file/...` page is turned into the file's direct download
  address on its own. Only an https address on MediaFire's own hosts is followed.
- **PlexAI's Chrome extension identity:** the extension keeps PlexAI's earlier extension ID, and the
  browser host is `com.plexai.host`.
- **Its own place on the computer:** settings and the list in `%APPDATA%\PlexAI-Next`, the
  programs in `%LOCALAPPDATA%\Programs\PlexAI`. A Mister Download Manager on the same computer
  is left alone.
- **A per-user setup and uninstaller** (`tools/installer/plexai/`), made with Windows' own
  IExpress. It needs no administrator rights and adds PlexAI to Settings → Apps.
- **No updates from MDM's releases:** they would replace PlexAI with MDM, so a new PlexAI is built
  from this repository.

Everything else is Mister Download Manager's work: multi-connection downloads, torrents and
magnet links, videos through yt-dlp, debrid accounts, archive extraction, the queue and scheduler,
the remote control for a phone, the MCP server for AI assistants, and 86 languages. See
[README.MDM.md](README.MDM.md) for MDM's own description and [PLEXAI.md](PLEXAI.md) for every
change in detail.

## Install

Download `PlexAI-<version>-Setup.exe` from Releases and run it. It installs for your Windows user
only. To catch downloads from Chrome, open `chrome://extensions`, turn on Developer mode, choose
**Load unpacked** and pick `%LOCALAPPDATA%\Programs\PlexAI\extension\chromium`.

To remove it: Settings → Apps → PlexAI → Uninstall. You are asked before your list and settings
are deleted; downloaded files are never touched.

## Build

Windows 10 or 11 with Rust (the toolchain in `rust-toolchain.toml`):

```powershell
cargo build --release -p mdm-app -p mdm-nmhost -p mdm-cli -p mdm-mcp
powershell -ExecutionPolicy Bypass -File tools\installer\plexai\build-setup.ps1 -NoBuild
```

`cargo test --workspace` runs MDM's tests together with PlexAI's (the MediaFire resolver's are in
`crates/engine/src/sites/mediafire.rs`).

## Support

PlexAI is free, with no ads and no sign-up. If it helps you:

- [Support PlexAI on GitHub Sponsors](https://github.com/sponsors/Artaniel901) (Artaniel901)
- [Support Mister Download Manager's creator](https://github.com/sponsors/anefzaoui) (Ahmed
  Nefzaoui), whose work most of PlexAI is

The app has the same links: Help → Support PlexAI, and both of them in Help → About.

## Licence and credits

GPL-3.0-or-later, as Mister Download Manager is ([LICENSE](LICENSE)). Mister Download Manager is
Copyright (C) 2026 Ahmed Nefzaoui; its third-party credits are in [ATTRIBUTION.md](ATTRIBUTION.md).
PlexAI's changes are by Artaniel901. If you share PlexAI, share its source as well.

PlexAI is not Mister Download Manager and is not made or endorsed by its creator. Bugs in PlexAI
belong in this repository's issues, not MDM's.
