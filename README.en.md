<!-- Translated from README.md @ b5b7cf0, version 1.8.0 -->

[中文](README.md) · [English](README.en.md) ｜ [用户手册](docs/GUIDE.md) · [User Guide (EN)](docs/GUIDE.en.md)

# rvifm

> A vim-style, dual-pane terminal file manager written in Rust. Inspired by vifm's interaction model — not a fork, and not behaviorally compatible. Goal: **useful with zero configuration; customization is a bonus**.

> **Canonical document**: [README.md](README.md) (Chinese). This English overview is a derived view — do not edit numbers by hand. Versions, baselines and metrics are checked by `scripts/harness_check.py`.

> **Install**: crates.io is still at 1.6.0 (`cargo install rvifm`); the latest features are in the [v1.8.0 GitHub Release](https://github.com/wideweide/rvifm/releases) archives(https://github.com/wideweide/rvifm/releases) archives (Linux, Windows, Android aarch64 + SHA256SUMS). CI covers Linux, Windows and macOS.

## Why rvifm

vifm is mature and powerful, but many core abilities depend on external tools and manual setup: FUSE or `archivemount` for archives, Nerd Font plugins and `vifmrc` edits for icons, external GUI viewers for images, per-extension `filetype` rules for opening files, and an fzf + SQLite stack for fuzzy jumping.

rvifm compiles these abilities into the binary as default behavior while keeping vim-style keybindings familiar to vifm users. This is not a line-by-line port; the feature list from vifm's official documentation is the spec, with simplification and redesign allowed.

## Highlights

- **Dual pane and tabs from day one.** Each tab owns its location, cursor, scroll position and search state. The undo stack is global, so `u` correctly reverses operations performed in another tab.
- **Archives as directories.** `.zip`, `.tar`, `.tar.gz`, `.tgz`, `.tar.xz`, `.tar.bz2`, `.tar.zst`, `.7z`, `.rar`, `.iso`, `.deb` (virtual `data/`), `.AppImage` (type 2) and zip containers (`.jar`, `.apk`, `.war`) browse as read-only virtual directories — no FUSE, no kernel module, no external helper. Archive creation (`:archive`) covers zip/tar/tar.gz/7z in pure Rust with external CLI fallback for rar/cab/lzh/tar.xz/tar.bz2/tar.zst, plus checksum files.
- **Image preview that always works.** `ratatui-image` probes native protocols (Kitty / iTerm2 / Sixel), falls back to Unicode halfblocks unconditionally, and optionally uses an external character-art tool. Überzug++ and Chafa are never required. On Android/Termux, protocol query is off by default and goes straight to halfblocks.
- **Icons and themes built in.** `devicons` for glyphs, `opaline` for TOML themes (default `gruvbox-dark`, bundled light `snowwhite`, `:colorscheme` at runtime). Without Nerd Font, icons degrade to plain text rather than panicking.
- **Zero-config file opening.** `Enter` uses the system opener (`gio open` / `xdg-open` / `open` / `start`). TOML rules (`prepend_rules` / `append_rules` / `rules`) use the same layering model as keybindings. Executables show a readable hint instead of auto-executing.
- **Native frecency.** `rvifm pick` and `rvifm record` expose an fzf-like stdin/stdout contract backed by `redb` — no fzf, no SQLite. `pick` is strictly read-only; only a successful `cd` or file open records a visit.
- **Interactive tutor.** `:tutor` offers **14 modules / 154 items, covering 64/68 commands (94.1%)** in a sandboxed, self-checking course; practice operations are real but do not pollute frecency. Progress and mistakes persist by stable ID; 11 cultivation-realm ranks track mastery.
- **Runtime i18n.** Chinese (`zh-CN`) is the default and canonical language; `en-US` is the first derived locale. Auto-detection uses `LC_ALL`/`LANG` > `zh-CN`, with `:lang [zh-CN|en-US|auto]` hot-switching and persistence in `locale.toml`; missing translations fall back to Chinese. Statusline mode names and cultivation-realm names are not translated.
- **Everyday tooling.** Search/filter, marks and bookmarks, SFTP/FTP/WebDAV, Docker container VFS and phone adb/MTP access, remote configuration list, background jobs, directory compare, batch operations, interactive `:replace`, and maintenance commands (`:du`, `:dup`, `:checksum`, `:sync`, `:extract`), plus a git status column and `gi` for external git TUIs.

## Install and quick start

```bash
# Download the v1.8.0 archive from GitHub Releases
cargo install rvifm            # installs crates.io 1.6.0; only `rvifm` is shipped
rvifm
:help                          # in-app help
:tutor                         # interactive guided course (recommended for first run)
```

Linux and Windows are primary targets; macOS is best-effort; **Android/Termux (aarch64) is natively supported** via an NDK-built PIE release archive (Android 10+, 16KB-page kernels). Older static non-PIE aarch64 musl archives can run through a `qemu-aarch64` wrapper (see README/GUIDE). Nerd Font is needed for icons; PDF visual preview needs optional tools or the `pdf-visual` feature (text extraction works out of the box). Everything else — archive browsing, image halfblocks fallback, Office preview, frecency — has no external dependency.

## Configuration

Customization lives in one `~/.config/rvifm/config.toml` and follows one three-layer model: `prepend` to override defaults, `append` to add to them, and the bare key to replace the table entirely. Keybindings, opener rules and themes use the same shape:

```toml
[normal]
prepend_keymap = [{ on = "P", run = "put_move" }]

[opener]
edit_text = { run = "nvim %s", block = true }

[open]
append_rules = [{ name = "*.md", use = ["edit_text"] }]
```

Switch language at runtime with `:lang [zh-CN|en-US|auto]` (no argument / `auto` returns to system-language auto-detection; explicit choice persists in `locale.toml`). Ordinary users do not need to write any configuration at all.

## Non-goals

No Vim script engine, no plugin system, no FUSE or `archivemount`, no fzf or SQLite as required dependencies, no embedded video playback, no writes inside archives, no nested archive recursion, and no behavioral parity with vifm. The project is an independent reimplementation, not a derivative of vifm source.

## Documentation

- [README.md](README.md) — Chinese canonical overview
- [docs/GUIDE.md](docs/GUIDE.md) / [docs/GUIDE.en.md](docs/GUIDE.en.md) — user manual
- [AGENTS.md](AGENTS.md) — execution protocol (Chinese)
- [docs/SPEC.md](docs/SPEC.md) / [docs/COMPARISON.md](docs/COMPARISON.md) — requirements and capability self-assessment
- [CONTRIBUTING.md](CONTRIBUTING.md) / [CONTRIBUTING.en.md](CONTRIBUTING.en.md) — contributor entry (dev setup, L0 gate, workflow, hard constraints)
- [CHANGELOG.en.md](CHANGELOG.en.md) / [docs/COMPARISON.en.md](docs/COMPARISON.en.md) — derived English changelog and capability self-assessment
- [docs/SPEC.en.md](docs/SPEC.en.md) / [docs/CONTRACT-MATRICES.en.md](docs/CONTRACT-MATRICES.en.md) — derived English SPEC summary and contract state × key matrices (Chinese canonical)

## License

`MIT OR Apache-2.0` dual license.
