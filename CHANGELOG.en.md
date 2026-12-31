<!-- Translated from CHANGELOG.md @ b5b7cf0, version 1.7.0 -->

[中文](CHANGELOG.md) · [English](CHANGELOG.en.md) ｜ [用户手册](docs/GUIDE.md) · [User Guide (EN)](docs/GUIDE.en.md)

> **Derived view**: [CHANGELOG.md](CHANGELOG.md) (Chinese) is canonical. This English file translates `[Unreleased]` and the `1.7.0` release notes; releases `1.6.0` and earlier remain Chinese-only. Do not edit numbers by hand.

# CHANGELOG

Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versioning follows [SemVer](https://semver.org/).

## [Unreleased]

### Remote list, phone access and UI cleanup (2026-12-31)

- **REMOTE-LIST / REMOTE-UX**: `:remote` with no arguments opens a navigable/editable remote list merging `remotes.toml`, `~/.ssh/config` Host, and in-session `temp` entries; Name/Source/IP columns, `S` sorting, visible-column `/`/`=` search and filter, centered Normal/Insert form, `yy`/`yf`/`p`/`e`/`d`/`dd`/`u`, and an inline connecting transition; `:remote user@ip` temp entries can be promoted to persistent config.
- **PHONE-REMOTE**: two new remote-list sources — `adb` (auto-discovered via `adb devices`, `AdbFs` implementing `RemoteFs`, default `/sdcard`, `adb push` writes and trash undo; scrcpy / wireless adb devices work the same way) and `mtp` (auto-discovered Linux GVfs `mtp:host=*` mounts with friendly aliases, opened directly as physical directories); `remotes.toml` supports `protocol = "adb"|"mtp"` and `adb://`/`mtp://` clipboard links; source sort order is `toml < ssh < temp < adb < mtp`.
- **I18N-CMD / I18N-LANG-ARGS / I18N-TRANSLATE**: `:lang [zh-CN|en-US|auto]` hot-switching with `locale.toml` persistence and removal of `[ui] language`; S4 argument panel lists all three languages with descriptions; `en-US` tutor resources now cover all 14 modules / 154 items, and all 7 `*.en.md` derived docs are aligned with the latest code and documentation progress.
- **SORT-HINT-CLEAN / MSG-TTL / GREP-PARENT-1**: removed the persistent middle `[sort: ...]` hint in favor of a compact focused-pane multi-field right prefix; transient messages auto-clear after ~3 seconds or on focus/tab change; the `..` row allows read-only `:grep` / `:find` scoped to the current directory.

### i18n and tutor coverage (2026-12-31)

- **I18N-RT runtime localization**: `rust-i18n =4.2.4` (MIT, pure Rust compile-time codegen) with `locales/<domain>.<locale>.toml` resources. Initial priority `[ui] language` > `LC_ALL`/`LANG` > `zh-CN` (superseded by `:lang` + `locale.toml` in I18N-CMD above); missing translations fall back to Chinese with no bare keys or panics. Minimal UI set of 23 keys plus English tutor module names/descriptions, all `tutor_meta`/`core_nav` item bodies, and guide copy; other tutor items can be translated by adding resource keys with no code changes. Statusline mode names and cultivation-realm names are not translated.
- **TUTOR-COVER**: audited tutor coverage against six contracts, added 20 items and updated 5 outdated descriptions; 14 modules / 129 → 149 items, command coverage 61/67 (91.0%) → 63/67 (94.0%), adding `:docker` and `:thumbs`. Stable IDs, judging logic, progress persistence and 11 realm ranks unchanged.
- **I18N-NAV / I18N-EXPAND**: bilingual navigation links atop `README.md`/`README.en.md`; after aligning Chinese docs with code, added a bilingual contributor entry and derived English translations (English is not an acceptance basis; Chinese is canonical).
- **I18N-AUDIT**: corrected help/doc counts (149 items, 23 keys, 15/134 tutor translation coverage); added English `tutor_mode_names`; locale availability now comes from the embedded resource list plus a `build.rs` watcher for `locales/`; refreshed English baselines and extended R16 (help counts and baseline-hash validation).

### Command input, fish history and Android/Termux (2026-12-30 ~ 31)

- **CMD-UX-A/B1/B2/B3**: in-memory cmd-frecency snapshot (eliminates redb replay per keystroke); S4 `Enter` executes the typed line when no argument candidate is selected, `Ctrl-Enter` executes directly; `~/.local/share/fish/fish_history` is parsed live; `rvifm init` exposes `jr` and warns about existing `Ctrl-T`/`Ctrl-R` bindings; `rvifm cmd` toggles frecency ↔ reverse-chronological order with `M`/`Ctrl-R`.
- **ANDROID-TERMUX-1**: release CI adds `aarch64-linux-android` (NDK API 24+, PIE / 16KB page alignment) as a fourth archive target; Android/Termux defaults to halfblocks image preview (`RVIFM_IMAGE_PROTOCOL_QUERY=1` opts back in); README/GUIDE/help document the `qemu-aarch64` wrapper for older static non-PIE musl archives.

## [1.7.0] - 2026-12-25

### Release overview (2026-11-28 ~ 2026-12-25)

- **Docker container VFS**: `:docker` container list and in-container browsing, read-only detail/stats preview, logs and shell, text editing and bidirectional copy (undoable), write-operation boundaries and entry caps; container-list focus/search/filter/opposite-pane preview/paste positioning refined continuously.
- **Archives and previews**: `.AppImage` type 2 read-only VFS, `.deb` background sub-range indexing, in-archive member preview recovery, 1980 DOS sentinel and zip mtime/mode fidelity, creation/extraction preserving mtime and Unix permissions, dual-pane index progress and queue hints; removed the fixed `.deb` size cap.
- **UI and interaction**: popup overlays no longer obscure underlying content + rounded focus borders, `:help` view aligned with Vim navigation, right-click focus and menu sourcing, statusline multi-key prefix display, unified count prefixes and viewport stickiness, preview maximization and global pending-key handling, sort applied after session restore, `:recent` folded into the `o` panel `M` sort mode.
- **Cross-platform test fixtures**: fixed Windows path expectations / directory mtime / zip Unix system and macOS long temporary path title assertions; restored dual-platform CI.

### UX-FIX-1220 (2026-12-21, unreleased at 1.7.0)

- Added `.AppImage` type 2 (ELF runtime + appended SquashFS) read-only VFS via pure Rust `fs-squashfs` (`pure-zstd`, no C binding) with random access; computes appended SquashFS offset from ELF section headers and validates `hsqs`; listing/read/metadata/streaming extraction align with the 64MB read guard; type 1 (deprecated ISO 9660/zisofs) and corrupt/non-AppImage files give readable errors.
- Archive/session/statusline fixes: `.deb` relaxed member cap with `data.tar.*` sub-range background indexing/progress/persistent cache; session restore keeps left/right pane scroll viewports; right pane shows default sort indicator `name↑`; streaming tar index normalizes `./` prefixes; `yyp`/`:extract` stream extraction breaks through the 64MB in-memory guard; index progress polling runs before drawing and forces a redraw on completion.

### UX-FIX-1219 (2026-12-19, unreleased at 1.7.0)

- Successful `dd`/`DD`/right-click/`:tag delete` of physical files or directories also removes matching `dir`/`file` frecency records (recursive subtree cleanup, `cmd` topic preserved); `u` restores them.
- Removed TUI `:keyword` command, completion and tutor teaching; path bookmarks use `:bmark`/`:bmarks`/`:bmgo`/`:delbmarks` and `m<char>`/`'<char>` (CLI `rvifm record --keyword` and shell `M <kw>` remain).
- `o` frecency panel, `O`/`:find` results and external picker path names use the same type coloring as the directory list; query matches stay yellow-on-black while unmatched segments keep type colors.
- Directory-list Normal `Esc` clears committed `/` search highlights and counts; `:view`/frecency preview `Esc` first clears query highlight and keeps the preview, then closes/returns.
- External `rvifm pick`/`list --interactive` use a fixed popup overlay (no alternate screen); content outside the border remains intact; exit clears only the popup area. `:file` menu likewise clears/draws only its own overlay.
- Archive previews with an index/members no longer repeat the `Archive <path> (N entries, read-only)` header (no index still shows METADATA); unmatched/unknown types such as extensionless ELF show only the METADATA panel, no automatic text/hex rendering (`:binary`/`:hex` remain explicit).
- Mouse wheel scrolls by pointer region: left/right directory panes scroll their own cursor regardless of focus, preview area scrolls preview content; LiveFind and frecency panes distinguish list vs preview; outside scrollable regions falls back to the focused region.

> Earlier `1.7.0` detail subsections (UX-FIX-1218 through REL-8) and all `1.6.0` and older releases are documented in [CHANGELOG.md](CHANGELOG.md) (Chinese canonical).
