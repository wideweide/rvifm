<!-- Translated from docs/SPEC.md @ b5b7cf0, version 1.7.0 -->

[中文](SPEC.md) · [English](SPEC.en.md) ｜ [贡献指南](CONTRIBUTING.en.md)

# SPEC — rvifm Requirements (Partial English Summary)

> **Scope notice**: This is a **partial English summary** — it translates the document's purpose, terminology, general principles, global MUST / SIMPLIFIED / OUT_OF_SCOPE tiers, and an index of major sections. It is **not** a full translation of the 5,000+ line Chinese [SPEC.md](SPEC.md). **Chinese SPEC.md is the sole source of truth**; English is for contributors locating topics only and is **not** an acceptance basis. Per-section MUST details and all batch decisions live in the Chinese SPEC and `docs/*-CONTRACT.md`.

## Document role

[SPEC.md](SPEC.md) is rvifm's sole requirements source: what to build and to what degree. Discussion and rationale live in [NOTES.md](NOTES.md); execution order is [TASKS.md](TASKS.md); acceptance criteria are [ACCEPTANCE.md](ACCEPTANCE.md).

- Positioning: a vim-style TUI file manager in Rust referencing vifm's interaction model — **not a fork, not behaviorally compatible**.
- Spec source: vifm's official docs/wiki feature list plus this project's confirmed simplifications and redesigns.
- Scope tiers: **MUST** (required), **SIMPLIFIED** (allowed simplification), **OUT_OF_SCOPE** (explicitly not done).

## 1. Terminology

| Term | Meaning |
|---|---|
| Physical | Real filesystem path |
| Archive | Virtual path inside an archive, of form `host:/inner/path` |
| Tab | Independent browsing context owning its `Location`, cursor, scroll and search state |
| tag | `t` marks files for batch operations; **not** marks |
| mark | `m` + letter records a path, `'` + letter jumps to it; implemented on frecency persistence (M25-2), sharing data with bookmarks |
| Action | Atomic file-operation semantic such as `Yank`, `PutMove`, `PutCopy` |
| UndoableOp | Record of an undoable operation, carrying its tab and path |
| frecency | Ranking by visit frequency with time decay |
| pick | Read-only fuzzy selector subcommand |
| record | Sole subcommand writing visit events |
| PreviewRenderer | Shared preview rendering abstraction used by the TUI and `pick` |
| opener | File-opening rules and command configuration |
| Remote list | `:remote` configuration management view merging `toml` / `ssh` / `temp` / `adb` / `mtp` sources |
| AdbFs / MTP | Phone VFS via external `adb` CLI, and direct physical access to GVfs-mounted USB file-transfer devices |

## 2. General principles

1. **Usable with zero config**: daily browsing, opening, previewing, archive browsing and undo work with no config file.
2. **Customization is a bonus**: all customization follows one layering model — default works → `prepend` overrides → `append` supplements → bare key replaces the table.
3. **Core loop first**: M0–M2 must work, especially `u` undo; later milestones are enhancements and do not block v0.1.0.
4. **No behavioral parity**: do not replicate the vifm man page line by line; simplification, redesign and incompatibility are allowed.
5. **Built-in first**: capabilities solvable at compile time are not delegated to plugins, external scripts or kernel modules.
6. **Clear read-only boundaries**: archives are read-only; frecency `pick` is read-only; there is a single write entry (`record`).

## 3. Global scope tiers

### 3.1 Global MUST

- Linux / Windows primary; macOS best-effort.
- Directory browsing, multi-tab, file operations, undo, selection/batch ops, search, configuration and help.
- Archive browsing without FUSE or external mount tools.
- Built-in icons and themes without vifm plugins.
- Image preview always has a halfblocks fallback on terminals without native graphics protocols.
- Zero-config file opening with TOML layered customization.
- Frecency without fzf, SQLite or a background daemon.
- CI covers Linux + Windows from M0.

### 3.2 Global SIMPLIFIED

- Configuration uses TOML; no Vim script.
- Command mode implements a minimal `:` subset.
- Office preview performs text/Markdown extraction only; layout fidelity is not guaranteed.
- PDF preview prefers text extraction; visual preview goes through an optional pure-Rust backend (`pdf-visual` feature) or optional external tools.
- Archive VFS covers `.zip` / tar family / `.7z` / `.rar` / `.iso` / `.deb` / `.AppImage` (type 2); Office/ODF zip containers go to the system opener rather than archive VFS.
- Theme count follows `opaline` built-ins; `tui-nuances` may be used if theme quantity takes priority.
- Keymap parsing prefers the `keymap-rs` family, falling back to a lightweight self-written Trie if requirements are not met (M10-7 chose the Trie).

### 3.3 Global OUT_OF_SCOPE

- Behavioral parity with vifm; line-by-line man page equivalence.
- Vim script engine, plugin system, user-defined Action implementations.
- Full Vim engine (`narwhal-vim` / `vimcore` / `hjkl-engine`).
- FUSE, `archivemount`, fzf, SQLite, Überzug++, Chafa as required dependencies.
- Writing, deleting, renaming or moving archive members.
- Recursive nested archive browsing.
- Embedded video playback.
- AppImage type 1 (deprecated ISO 9660 / zisofs) browsing.
- PDF rendering engines as default/required dependencies (`tdf` / `pdfium-render` forbidden; `exprim` allowed only under the non-default `pdf-visual` feature, pinned `=0.4.0`).
- Guaranteed zero-config visual PDF preview (default build promises text extraction + optional external tool fallback).
- Embedded SVG or font files; Nerd Font remains terminal-provided.

## 4. Global behavior contracts — section index (Chinese canonical)

| Section | Topic |
|---|---|
| §4.1 | Navigation and paths |
| §4.2 | Multi-tab and state |
| §4.3 | Undo |
| §4.4 | Search, filter and jumping |
| §4.5 | Archive browsing |
| §4.6 | Frecency selector |
| §4.7 | Icons and themes |
| §4.8 | Declarative keymaps |
| §4.9 | Preview and file opening |
| §4.10 | Platforms and CI |
| §5 | Milestone specifications M0–M126 and subsequent maintenance batches (AUDIT / CONTRACT / I18N-RT / TUTOR-COVER / I18N-EXPAND / REMOTE-LIST / PHONE-REMOTE / I18N-TRANSLATE / etc.) |

Behavior rules are also specified in the Chinese `docs/*-CONTRACT.md` files (VIEW / COMMAND / STATUSLINE / SEARCH / LIST / FRECENCY / ARCHIVE / DOCKER / OVERLAY / REMOTE); their state × key matrices are summarized in [CONTRACT-MATRICES.en.md](CONTRACT-MATRICES.en.md). Rationale and rejected alternatives are in `docs/NOTES.md`.
