<!-- Translated from README.md @ 335bb54, version 1.7.0 -->

[中文](README.md) · [English](README.en.md) ｜ [用户手册](docs/GUIDE.md) · [User Guide (EN)](docs/GUIDE.en.md)

# rvifm

> A vim-style, dual-pane terminal file manager written in Rust. Inspired by vifm's interaction model — not a fork, and not behaviorally compatible. Goal: **useful with zero configuration; customization is a bonus**.

> **Canonical document**: [README.md](README.md) (Chinese). This English overview exists for sharing; it is a derived view — do not edit numbers by hand. Versions and metrics are checked by `scripts/harness_check.py`.

> **Install**: `cargo install rvifm` installs 1.6.0. Prebuilt musl archives are on the [GitHub Releases page](https://github.com/wideweide/rvifm/releases) (v1.6.0). CI covers Linux, Windows and macOS.

## Why rvifm

vifm is mature and powerful, but many of its core abilities depend on external tools and manual setup: FUSE or `archivemount` for archives, Nerd Font plugins and `vifmrc` edits for icons, external GUI viewers for images, per-extension `filetype` rules for opening files, and an fzf + SQLite stack for fuzzy jumping.

rvifm takes a different route: **compile these abilities into the binary as default behavior**, while keeping vim-style keybindings familiar to vifm users. This is not a line-by-line port; the feature list from vifm's official documentation is the spec, with simplification and redesign allowed.

## Highlights

- **Dual pane and tabs from day one.** Each tab owns its location, cursor, scroll position and search state. The undo stack is global, so `u` correctly reverses operations performed in another tab.
- **Archives as directories.** `.zip`, `.tar`, `.tar.gz`, `.tgz`, `.tar.xz`, `.tar.bz2`, `.tar.zst`, `.7z` and zip containers (`.jar`, `.docx`, `.xlsx`, `.pptx`, `.apk`, `.war`) browse as virtual directories — no FUSE, no kernel module, no external helper. Archive browsing is strictly read-only and never enters the undo stack.
- **Image preview that always works.** `ratatui-image` probes native protocols (Kitty / iTerm2 / Sixel), falls back to Unicode halfblocks unconditionally, and optionally uses an external character-art tool. Überzug++ and Chafa are never required.
- **Icons and themes built in.** `devicons` for glyphs, `opaline` for TOML themes with built-in presets (default `gruvbox-dark`, bundled light `snowwhite`). Nerd Font is supplied by your terminal; without it, icons degrade to plain text rather than panicking.
- **Zero-config file opening.** `Enter` uses the system opener (`gio open` / `xdg-open` / `open` / `start`). TOML rules (`prepend_rules` / `append_rules` / `rules`) use the same layering model as keybindings.
- **Native frecency.** `rvifm pick` and `rvifm record` expose an fzf-like stdin/stdout contract backed by `redb` — no fzf, no SQLite. `pick` is strictly read-only; only a successful `cd` or file open records a visit.
- **Interactive tutor.** `:tutor` starts a sandboxed, self-checking course; practice operations are real but do not pollute frecency. Progress and mistakes persist by stable ID, so updates to the course do not lose your place.
- **Everyday tooling.** Search/filter, marks and bookmarks, SFTP remote browsing, background jobs, directory compare, batch operations, and maintenance commands (`:du`, `:dup`, `:checksum`, `:sync`, `:extract`), plus a git status column and `gi` to hand off to an external git TUI.
- **Behavior contracts.** View, command-line, search and statusline behavior are specified in `docs/*-CONTRACT.md` and pinned by regression tests.

## Install and quick start

```bash
cargo install rvifm            # or download a v1.6.0 archive from GitHub Releases
rvifm                          # only `rvifm` is shipped; see :help for local alias options
:help                          # in-app help
:tutor                         # interactive guided tour (recommended for first run)
```

Linux and Windows are primary targets; macOS is best-effort. Nerd Font is needed for icons; PDF visual preview needs optional tools or the `pdf-visual` feature (text extraction works out of the box). Everything else — archive browsing, image halfblocks fallback, Office preview, frecency — has no external dependency.

## Configuration

All customization lives in one `~/.config/rvifm/config.toml` and follows one three-layer model: `prepend` to override defaults, `append` to add to them, and the bare key to replace the table entirely. Keybindings, opener rules and themes use the same shape:

```toml
[normal]
prepend_keymap = [{ on = "P", run = "put_move" }]

[opener]
edit_text = { run = "nvim %s", block = true }

[open]
append_rules = [{ name = "*.md", use = ["edit_text"] }]
```

Ordinary users do not need to write any configuration at all.

## Non-goals

No Vim script engine, no plugin system, no FUSE or `archivemount`, no fzf or SQLite as required dependencies, no embedded video playback, no writes inside archives, and no behavioral parity with vifm. The project is an independent reimplementation, not a derivative of vifm source.

## Documentation

- [README.md](README.md) — Chinese canonical overview
- [docs/GUIDE.md](docs/GUIDE.md) — Chinese user manual
- [AGENTS.md](AGENTS.md) — execution protocol (Chinese)
- [docs/SPEC.md](docs/SPEC.md) — requirements and boundaries (Chinese)

## License

`MIT OR Apache-2.0` dual license.
