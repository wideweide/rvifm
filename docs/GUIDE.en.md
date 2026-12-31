<!-- Translated from docs/GUIDE.md @ b5b7cf0, version 1.7.0 -->

# rvifm User Guide

> **Scope**: this guide is for first-time users — topic-by-topic sections with a minimal example each. For an in-app quick reference press `:help` (the help page is embedded and follows the version). Configuration details and project background live in [README.en.md](../README.en.md) / [README.md](../README.md) (Chinese is canonical). rvifm follows vifm's interaction model; it is neither a fork nor behaviorally compatible.

## 1. Install and launch

> Recommended: download the **v1.7.0** GitHub Release archive (with `rvifm` and SHA256SUMS); crates.io is still at 1.6.0 (`cargo install rvifm`). Only `rvifm` is shipped; create a local `rv` alias as described in the in-app `:help` ("Short alias (optional)").

```bash
cargo install rvifm          # crates.io 1.6.0; installs rvifm only
rvifm                        # launch
rvifm --help                 # CLI help
```

- Linux and Windows are primary targets, macOS best-effort, and **Android/Termux (aarch64) is natively supported** via the NDK-built PIE release archive (`rvifm-<version>-android-aarch64.tar.gz`, Android 10+, 16KB-page kernels). Older `linux-aarch64-musl` static non-PIE archives can be run via a `qemu-aarch64` wrapper; see the Chinese README/GUIDE for the wrapper snippet and `RVIFM_IMAGE_PROTOCOL_QUERY=0`.
- Works with zero configuration on first launch: default theme `gruvbox-dark` (39 built-in themes plus bundled light `snowwhite`; see §11).
- Recommended terminal: Nerd Font displays file icons; without it icons degrade to plain text with no loss of function.
- Session state (tabs and locations) is saved on exit and restored on next launch (`[ui] session_restore`).

## 2. Five-minute quick start

> crates.io is at 1.6.0; GitHub Release has the latest v1.7.0 archives.

> **New users**: type `:tutor` to enter the guided tutor — 14 modules / 154 exercises covering 64 of 68 commands (94.1%) (navigation / file ops / search / selection / marks / tabs & history / view & sort / archives / maintenance / command line / clipboard & git / remote). Practice keys stay active while the panel is shown: **Ctrl+Y** = mastered, **Ctrl+N** = not mastered (reviewed first next time), **Ctrl+Q** = exit. Progress is saved locally by stable ID, so removing or renaming items in later versions does not lose your place. On a first launch with no config, the tutor opens automatically. The module list is a full-width welcome dialog (80% height, full screen on tiny terminals). The progress area adapts its height: rank badge strip + info line + key hints. `:tutor reset <module>` resets a module; modules with history show only missed items with original numbering; `Enter` returns to the list after finishing a module. Practice runs in a temporary sandbox (`left/`, `right/`) — operations really happen but are not written to frecency. The first item of each module teaches how to use the tutor itself. The progress area shows eleven cultivation ranks with badges (Beginner → ... → True Immortal) and four sub-stages; the tutor is both an interactive course and a pre-release self-check list.

### 2.1 Browsing

```
j / k      move cursor down/up (wraps at ends)
l / Enter  enter a directory or browsable archive; Office/ODF/plain files use the system opener
h          go to the parent directory
gg / G     jump to top / last item
Ctrl-d / Ctrl-u   half page down / up
Tab        switch focus between panes (both panes navigate and run normal-mode commands)
```

Paths under HOME are abbreviated to `~/…` in the status line/breadcrumb (navigation still uses absolute paths). The tab bar supports mouse clicks to switch tabs; the separator is controlled by `[ui] pane_separator` (off by default). After `h` then `l` the previous cursor position in that directory is restored.

### 2.2 First file operation and undo

```
yy         yank the selected entries
p          paste (copy) into the current directory      P   paste (move)
dd         delete (app-internal staging, recoverable)   DD  permanent delete (strong prompt, irreversible)
u          undo the last operation (reverse order, across tabs)
cw         batch rename via $EDITOR
```

Minimal loop: `j` to a file → `yy` → `p` → copy appears → `u` → copy disappears. Deletes are undoable via staging; `DD` and explicitly irreversible operations are exceptions.

### 2.3 Archives (browse and create)

```
l / Enter  on a browsable archive: enter the read-only virtual filesystem
h          at archive root: return to the physical directory containing the archive
:archive zip backup   pack the focused pane's tagged set (or cursor entry) into backup.zip on the opposite pane
:archive              open the interactive dialog (format / checksum optional)
```

**Browsable archive formats** (read-only VFS): `.zip` `.tar` `.tar.gz` `.tgz` `.tar.xz` `.tar.bz2` `.tar.zst` `.7z`.

**System-opener document formats** (not VFS): Office `.docx/.xlsx/.pptx/.doc/.xls/.ppt`, ODF `.odt/.ods/.odp`; `l`/`Enter` hands off to the system default program (xdg-open/gio open/open/start).

Creation supports zip / tar / tar.gz / **7z** (built in) and rar / cab / lzh / tar.xz / tar.bz2 / tar.zst (external CLI fallback, tools must be on PATH). A checksum file is generated (md5 by default; sha256/none available). `:archive name.zip checksum=sha256` infers the format from the extension.

`:extract` with no arguments extracts the archive under the focused pane's cursor into the **opposite pane**; `left`/`right`/`current`/`opposite`/a path can override. Inside an archive, `yy` marks members and `p`/`P` in a physical directory extracts them (undoable). Archive previews list member names.

### 2.4 frecency jumping (frequent directories/files)

```
o          open the frecency search area (dirs/files merged, ranked by usage)
O          live recursive find: background streaming scan of the current directory, instant input filtering
:j / :J    same area, directories only / files only
:recent    recent-items overlay (by last access time, newest first)
dd / u     delete / restore a frecency record (not a file)
yf/yn/yc   copy the cursor result's path / name / content (without jumping)
gi         find the git repo of the cursor's directory/file and launch the interactive git TUI
'{char}    jump to a mark (set first with m{char}; multi-character keywords rank high in search)
```

More-used entries rank higher. Default frecency layout: **search/list in the focused pane, preview on the opposite pane** (M52). As you type, matching paths are highlighted and the candidate is previewed opposite; `l/Enter` jumps, and clicking a candidate jumps too. `[preview] fixed_side = true` switches to a fixed left search / right preview layout (applies to newly opened sessions). The SEARCH state shows a bordered input line with a visible cursor; NORMAL uses a plain hint line. In SEARCH mode `j/k` are typed characters — use `↑↓`/`Ctrl+J/K` to move; `Esc` returns to NORMAL while keeping the filter (`Ctrl+U` clears it). Preview debounce is configurable (`[ui] preview_debounce_ms`, default 100 ms). Text is always viewport-rendered with syntax highlighting; `/` queries overlay a yellow background without disabling highlighting; `G` in the viewer jumps to the last screen. Standalone `rvifm pick` uses left search / right preview. Data lives in the redb frecency store and accumulates across sessions.

Previews use a background worker plus generation tokens (M60): intermediate targets during fast `j/k` are never rendered; text reads, image decodes and archive listings all happen in the background. A braille spinner is shown while loading (static `[⋯]` with `[ui] animations = false` or `NO_COLOR`). Local text over `[preview] virtual_text_threshold` (default 1 MiB) is read through an mmap viewport (M61). Images are pre-scaled with SIMD in the background (M62). Directory tree previews are cached by mtime; JSON/Markdown have light structured previews (M63). With the `pdf-rust` feature, PDF visuals use pure-Rust rasterization (text extraction still comes first). Inside the frecency panel `Tab` always enters/leaves the preview (M59-8); `Shift+Tab` switches panes.

`O` live recursive find (M55 + SEARCH-1..5): from Normal mode, `O` opens a full-screen find view. A background thread reuses `:find`'s ignore traversal with depth-20 / 50k-entry guards.

| State | Enter | Exit | Traits |
|---|---|---|---|
| S1 input | `O` | Enter submits / Esc back to S0 | top input line + cursor; `↑↓`/`Ctrl+J/K` navigate |
| S2 Normal | S1 Enter / `:grep pattern` | Esc/Ctrl-C back to S0 | two panes (list + preview); input hidden |
| S2' viewer focus | S2 Tab | Tab back to S2 | viewer can scroll/search |
| S3 Visual | `v` in S2 | v/Esc back to S2 | j/k implicitly extend/shrink selection |
| S3' viewer focus | S3 Tab | Tab back to S3 | viewer can scroll/search |

S2/S3 keys: `j/k/gg/G` navigate, `v` enters Visual, `t` toggles tags, `J/K` extend selection, `yy` copies, `/` returns to S1 keeping the query, `Tab` switches to the viewer (same keys as preview navigation), `l/Enter` locates (file → parent directory, directory → cd), `Esc`/`Ctrl-C` exits. Result lists are read-only.

`:grep pattern` enters S2 directly; entries are `path:line: content` with a 10k cap. The viewer scrolls to the hit line and highlights the pattern.

### 2.5 Cultivation ranks (learning progress)

The tutor advances you through eleven **境界** (ranks), each with four sub-stages (初期 initial / 中期 mid / 后期 late / 圆满 perfect). Badge strips and rank names stay in Chinese (the cultivation theme); all other text is English. Progress thresholds and glyphs in `src/app/render.rs` are authoritative.

| Rank | TUI glyph | Min % | Unlock condition | Description |
|---|---|---|---|---|
| 入门 (Beginner) | `○` | ≥0% | — | Newcomer; stays here until any item is mastered |
| 炼气 (Qi Refining) | `⊙` | ≥1% | Master any first item | Qi condenses; basic navigation formed |
| 筑基 (Foundation) | `▤` | ≥5% **and** core_nav complete | Foundation laid; file operations no longer nerve-wracking |
| 金丹 (Golden Core) | `●` | ≥15% | — | Core condensed; undo/batch operations flow naturally |
| 元婴 (Nascent Soul) | `◉` | ≥30% | — | Beyond mortal; search/archive/preview all work |
| 化神 (Spirit Severing) | `✧` | ≥45% | — | Divine sense outward; frecency follows thought |
| 炼虚 (Void Refining) | `◇` | ≥60% | — | Empty void forged; remote/SFTP like treading flat ground |
| 合体 (Integration) | `◆` | ≥75% | — | Dao and self merge; git/maintenance commands integrated |
| 大乘 (Great Vehicle) | `✦` | ≥90% | — | Great Vehicle forming; all modules explored |
| 渡劫 (Tribulation) | `↯` | 100% with missed items | All mastered but unmastered records present | Heavenly tribulation; not afraid of high-risk ops |
| 真仙 (True Immortal) | `★` | 100% **with zero missed** | All mastered and zero wrong items | Merit complete; graduation |

> The badge strip uses theme-token colors that progress from **muted gray** (入门) through **warm gold** (真仙) — telling a "from mortal to immortal" story. Exact tokens follow your theme (`gruvbox-dark` default shown below); switch theme and the rank colors auto-adapt. HEX values are documentation-only — never hard-coded RGB in the TUI.

| Rank | Theme token | Fallback |
|---|---|---|
| 入门 | `text.muted` | `DarkGray` |
| 炼气 | `accent.deep` | `LightCyan` |
| 筑基 | `accent.tertiary` | `Brown` |
| 金丹 | `accent.primary` | `Yellow` |
| 元婴 | `success` | `LightGreen` |
| 化神 | `blue_dim` / `info` | `LightMagenta` |
| 炼虚 | `accent.secondary` | `LightPurple` |
| 合体 | `orange_dim` / `warning` | `LightYellow` |
| 大乘 | `yellow` / `warning` | `White` |
| 渡劫 | `error` | `LightRed` |
| 真仙 | `accent.gold` / `accent.bright` | `LightYellow` |

Each rank shows an **upgrade glyph** before the name on the info line (muted foreground, no background); glyphs are **not** rendered inside the badge strip itself:

| Beginner | Qi Refining | Foundation | Golden Core | Nascent Soul | Spirit Severing | Void Refining | Integration | Great Vehicle | Tribulation | True Immortal |
|---|---|---|---|---|---|---|---|---|---|---|
| `∘` | `◌` | `▦` | `◉` | `◎` | `✦` | `⟡` | `⬥` | `✶` | `ϟ` | `✵` |

On extremely narrow terminals (< 40 columns) glyphs are omitted and the info line shows only the rank name. Badge strip, contrast-driven foreground, wrapping/degradation rules, and the full animation spec are in the TUTOR-BADGE section at the end of this guide.

## 3. Browsing

- Dual panes are equivalent independent directory lists; shortcuts and commands act on the focused pane. `Tab` switches focus. `w` opens a preview **on the opposite pane** (the focus stays in the original pane); `j/k` there makes the opposite preview follow the cursor; `Tab` enters the preview pane (`j/k` scroll, `/` search), another `Tab` returns. `:view` always previews opposite. Both panes show `..` (hidden at root). `:`, `gt`/`gT`/`{N}gt`, `gg`, `o`, Visual/tag and `yy`/`p`/`P` work in the right pane too.
- `/` searches the focused pane: live jump to first match, substring highlighting and `i/N` count; `n`/`N` for next/previous.
- `={glob}` filters the focused pane; the filter is shown in that pane's top path line as `path (branch)  [filter: pattern]`; `Esc` clears.
- `f`/`F {char}` jumps to the first entry starting with the character (`;` repeats, `,` reverses).
- `z` sequences (vifm semantics, not Vim folds): `za` toggle hidden files, `zo` show, `zm` hide; `zR` temporarily reset all filters (snapshot), `zM` restore snapshot, `zO` clear the focused pane's permanent filter; `zt`/`zz`/`zb` position the cursor entry at viewport top/center/bottom without moving the cursor index (`[ui] scrolloff`).
- Mouse: click switches focus to the clicked pane and focuses the entry; clicking the focused row again opens it; right-click opens the context menu (left pane); wheel scrolls the focused pane.

## 4. File operations

| Key | Action | Undoable |
|---|---|---|
| `yy` / `Nyy` | yank into buffer (visual/tagged entries first) | — |
| `p` / `P` | paste copy / paste move | `u` |
| `dd` | delete (app-internal staging) | `u` or `:trash` |
| `DD` | permanent delete (strong prompt) | no |
| `cw` | batch rename via $EDITOR | `u` (whole batch) |
| `:rename s/old/new/[i]`, `prefix=`/`suffix=`/`seq=` | structured batch rename (`y` in preview) | `u` (per item) |
| `:copy` / `:move <dir>` | copy / move | `u` |
| `:link <dest>` | create symlink (bulk when dest is a directory) | `u` |
| `:mkdir` / `:touch` / `:mk` | create dir/file; `:mk` enters it | `u` |
| `y`/`yn`/`yf`/`yc` | copy entry name / name / full path / content (OSC52 first) | — |

Same-name targets error by default; deletes go through recoverable staging (`:trash` menu).

## 5. Selection and batch operations

```
v          visual selection (j/k extend, Esc exits)
t          tag/untag the current entry; inside visual, t commits/flips selection into tags and exits; J/K tag and move (:3K tags 4 entries)
:select {glob} / :unselect   tag/untag by pattern
:tag copy|move|delete <dir>  batch operation on tags (copy/move run in background, :jobs shows them)
```

## 6. Search and filters

```
/{word}     search in focused pane (incsearch + highlight + i/N)
n / N       next / previous match
={glob}     filter in focused pane (Esc clears)
f / F {ch}  first-character jump
:find {pat} recursive filename search (results = virtual directory, 10k cap)
            filters: --size [+-=]N[bkmg], --mtime [+-]N (days), --type f|d, --depth N;
            named searches: :find save <name> / :find load <name> (session only)
:grep {pat} content search (regex; entries = path:line: content; 10k cap)
```

`:find`/`:grep` results are virtual directories: `j/k` browse, `l/Enter` locate, `Esc`/`h` exit; previews work as in normal directories. They also work in remote (SFTP) views (remote `:find` has no filters or named searches).

## 7. Archives

- **VFS browsing** (read-only): `.zip` `.tar` `.tar.gz` `.tgz` `.tar.xz` `.tar.bz2` `.tar.zst` `.7z`.
- **System opener** (not VFS): Office `.docx/.xlsx/.pptx/.doc/.xls/.ppt`, ODF `.odt/.ods/.odp`.
- **Creation**: `:archive [zip|tar|tar.gz|7z] <name> [checksum=md5|sha256|none]` (four built-in formats); rar/cab/lzh/tar.xz/tar.bz2/tar.zst use external CLIs (PATH probing, graceful failure).
- Large-directory packing runs in the background (`:jobs`); a checksum file is written on completion.
- Archive member reads are capped at 64 MB and xz decompression is length-limited — over-limit inputs yield a readable error, never OOM.

## 8. Jumping (frecency / marks / bookmarks)

```
o / :j / :J    focused-pane embedded frecency search (see §2.4)
O              live recursive find (see §2.4)
:recent        recent-items overlay
m{char}        mark the current entry (".." row = current directory)
'{char}        jump to the highest-ranked entry for that keyword
:bmark <tag...> / :bmarks / :bmgo <tag...> / :delbmarks   bookmark commands (shared frecency data; clearing keeps accumulated score)
```

Privacy: command text and visit records are written to the frecency store; `[frecency] ignore_patterns` excludes sensitive paths and commands (see README).

## 9. Views and tabs

```
:tabnew / :tabclose / gt / gT / {N}gt / :tabmove   tabs
:tabname <name>   name the current tab (no arg clears; persisted across restarts)
S                 sort dialog; :sort field,... multi-field sort
:tree [depth]     read-only tree snapshot
:compare [byname|bycontents]   compare panes; dp/do sync
:jobs             background jobs (x cancel, p pause/resume, Enter details)
:colorscheme [name]  switch theme at runtime
:trash            staging menu
:histprev / :histnext / :history   directory history
:goto <offset>    hex viewer offset jump (0x hex or decimal)
```

`w` on a binary file (NUL in the first 8 KB) opens the full **hex view**: 16 bytes per line (offset + hex + ASCII), viewport-windowed (≤1 MiB), read-only. The PDF viewer pages with `[`/`]` (text extraction first; visuals need `pdf-visual` or pdftoppm/mutool). CSV/TSV files render as aligned columnar tables with `N` jumping to a specific row and `T` toggling header highlighting. Image previews center both axes; small images keep their native size, large ones scale with Lanczos3 up to `[preview] image_max_side` (default 1600 px). Layout options: `[ui] layout = dual|single|preview-right|preview-bottom` (default `dual`). The sort dialog (`S`) also supports `:sort field,...` for multi-field sort in command form; each pane/tab keeps its own independent sort state.

### Sort dialog and sort state (SORT batch)

`S` opens a **non-fullscreen** sort dialog: only the dialog rectangle is cleared and painted, both panes stay visible; an opaque themed surface background and focused-colored border prevent bleed-through; title is only `Sort`. Fields:

```
(n)ame   (m)mtime   (s)ize   (e)xtension
```

The leading letter is the shortcut: `n/N`, `m/M`, `s/S`, `e/E` apply the corresponding field ascending/descending and close the dialog (lowercase asc, uppercase desc; `s/S` here means size, not shell). `j/k`/`↑/↓` navigate, `space` only toggles the highlighted field's direction (no apply), `enter` applies, `Esc` cancels. Footer:

```
j/k/↑/↓=navigate  space=toggle direction  enter=apply sort
Leading letter applies directly; lowercase=ascending, uppercase=descending
```

Sort state belongs to each pane of each tab and is independent of the directory: changing directories or returning from an archive with `h` keeps it (default name ascending). A new tab copies both panes' sort by value; the tabs are then independent. Sort is persisted per tab/pane in `session.toml` (legacy sessions fall back to the default); it is not written to TOML config. Multi-field `:sort name,size desc` remains command-only.

## 10. Remote (SFTP / FTP / WebDAV / Phone adb / MTP)

```
:remote                              open the remote configuration list
:remote <name>                       enter a configured remote VFS
:remote <user>@<ip>[:port]           temporary connection, also registers a `temp` row
```

### Remote list (configuration management)

`:remote` with no arguments opens the in-pane **remote configuration list** (not connection browsing), merging three configuration sources — `remotes.toml` (`toml`), bare `Host` aliases from `~/.ssh/config` (`ssh`), and in-session `:remote user@ip` connections (`temp`) — plus auto-discovered phone sources in priority `toml > ssh > temp > adb > mtp`:

| Source | Discovery | Name column | Host / IP column | Enter via `l` / `Enter` |
|---|---|---|---|---|
| `adb` | `adb devices` (scrcpy / wireless adb devices appear here too) | device model (`ro.product.model`) or serial | device serial | `Location::Remote` VFS via `AdbFs` (default root `/sdcard`, fallback `/storage/emulated/0`) |
| `mtp` | Linux GVfs mounts `$XDG_RUNTIME_DIR/gvfs`, `/run/user/<uid>/gvfs`, `~/.gvfs` under `mtp:host=*` | friendly device name (`gio info -a standard::display-name` preferred, else decoded dir name) | short mount dir name (full path in `w` detail `root`) | directly opens `Location::Physical(mount_path)` |

Auto-discovered entries are neither persisted nor deletable as configuration; `/` incsearch highlights visible columns (Name/Source/IP) without shrinking the list, `=` filters them, `S` opens the sort dialog (`n/N` name, `i/I` IP, `p/P` port, `s/S` source; lowercase ascending, uppercase descending, default `name↑`), `w` shows read-only details, `e`/`p` opens the centered form, `yy`/`yf` copy config snapshot / protocol URL, `d`/`dd` delete local config with confirmation, `u` undoes in reverse, and `:` is blocked inside the list.

**Phone access notes**: ① scrcpy itself is screen mirroring/control over adb, not a file protocol — `AdbFs` uses the external `adb` CLI for listing, reading, and `adb push` writes/trash undo; `unauthorized`/`offline` devices or a missing `adb` binary show a readable hint. ② GVfs MTP mounts are ordinary directories once mounted, so local browsing, preview, copy, delete and undo work unchanged; Windows/macOS have no automatic GVfs mount — register a path once via the F1 form with `protocol = "mtp"` + `root = <mount path>`, or enable USB debugging and use `adb` (`remotes.toml` supports `protocol = "adb"|"mtp"`, written only to `remotes.toml`). Full behavior is in `REMOTE-CONTRACT.md` §14.

**SSH protocols**: `protocol` in `remotes.toml` selects `"sftp"` (default), `"ftp"`, or `"webdav"`; FTP/WebDAV use pure std implementations with passwords injected via AskPass (never stored). Browsing, search and file operations use the same keys as local; connection failures auto-reconnect once and a failed transfer keeps its `.part` file. First-use host key confirmation: `strict_host_key = ask|accept|no` (default **ask**: overlay shows the fingerprint, `y` accepts and writes known_hosts, `n`/Esc aborts with no state change); changed fingerprints are refused by default. Also supports ProxyJump, ssh-agent (`SSH_AUTH_SOCK`, unix) and 30 s keepalive.

## 11. Configuration

Config directory: Linux/macOS `~/.config/rvifm/`, Windows `%APPDATA%\rvifm\`. On first launch rvifm generates a commented `config.toml`, plus `keymap.example.toml` and `opener.example.toml`; existing files are never overwritten.

| File | Purpose |
|---|---|
| `config.toml` | layered keymaps (`[normal]`/`[visual]`/`[view]` prepend/append/replace), opener rules, `[ui]`, `[preview]`, `[frecency]`, `[keymap]`, `[command]`, Linux `[ime]` |
| `keymap.example.toml` / `opener.example.toml` | generated examples |
| `themes/<name>.toml` | user themes (opaline TOML) |
| `remotes.toml` | remote entries incl. `protocol = "adb"|"mtp"` (data directory: `~/.local/share/rvifm/` or `%LOCALAPPDATA%\rvifm\`) |
| `locale.toml` | explicit UI language chosen by `:lang` (no argument / `auto` deletes it) |
| `session.toml` | auto-saved session (can be disabled) |

Minimal example — keybindings + theme on Linux with IME switching:

```toml
[ui]
theme = "gruvbox-dark"     # or dracula / snowwhite / custom theme name

[normal]
prepend_keymap = [
  { on = ["C-o"], run = "histprev" },
  { on = ["C-i"], run = "histnext" },
]

[ime]
enabled = true                 # Linux auto-detect; set false to disable
ibus_english_engine = "xkb:us::eng" # IBus English keyboard engine fallback
```

On Linux, entering Normal mode saves the current IME state and switches to English; re-entering a text-input mode (command, search, filter, rename) restores it. Fcitx/Fcitx5 deactivate the current state to preserve the engine; IBus uses the configured English engine. Defensive switching also happens on terminal FocusGained or `Esc` in Normal (250 ms throttle). The existing `s` shell/new-window path and FocusLost pause force-English-switching to avoid interfering with vim/Chinese input inside windows. It calls existing system commands (`fcitx5-remote`, `fcitx-remote`, `ibus`) with no new compile dependencies; `[ime] enabled = false` disables it.

### Language setting (`:lang`)

Supported locales: `zh-CN` (default and canonical source of truth) and `en-US` (first derived locale). Default resolution: `LC_ALL` > `LANG` > `zh-CN` (`C`/`POSIX` count as no match); `config.toml` no longer offers `[ui] language` (the old key is silently ignored).

Switch at runtime with the internal command; an explicit choice persists in a separate `locale.toml` in the config directory (never written to `config.toml`):

```vim
:lang en-US    " switch to English immediately and write locale.toml
:lang zh-CN    " switch to Chinese immediately and write locale.toml
:lang auto     " or no argument: delete locale.toml and return to system-language auto-detection
```

Unknown/unavailable locales produce a readable error listing available languages — no panic and no language change. Missing translations fall back to `zh-CN` — no bare keys and no panics. Statusline mode names stay uppercase English (`STATUSLINE-CONTRACT`), and the eleven cultivation-realm names stay in Chinese as proper nouns. Resources live in `locales/<domain>.<locale>.toml` (`ui.zh-CN.toml`, `ui.en-US.toml`, `tutor.zh-CN.toml`, `tutor.en-US.toml`); to contribute a translation, copy the `en-US` files to `<locale>`, keep all keys (including stable tutor module/item IDs) unchanged, and translate values only — no Rust code changes are needed. Rebuild after adding or editing files under `locales/`; `build.rs` watches the directory, so the resources are re-embedded without touching source files. `README.en.md` / `GUIDE.en.md` are derived documentation views, separate from runtime UI localization.

## 11.5 Command completion (M50 / M87 fzf alignment)

Typing `:` opens a bottom completion overlay (full width, two columns: command | description). M87: `:` enters completion mode (SEARCH state, 560 ms blinking cursor); `Esc` enters Normal, another `Esc` exits. Data source: `!` uses external shell history, otherwise internal commands. SEARCH input filters live and defaults to the first match.

Navigation: `↑/↓`, `Ctrl+j/Ctrl+k` (shared between SEARCH and Normal); Normal also supports `j/k/gg/G` and `yy`. `Tab` is **not** a navigation key here.

Fill/execute behavior:
- `Enter` with a match: fills the selection into the command line (editable before hitting Enter to execute)
- `Ctrl+Enter` with a match: executes directly
- No match: both execute the raw input

CMD-EXT auto-space: when filling a **concrete command name** (exact internal command or a matched external history line), one space is appended and the cursor lands after it — e.g. typing `:archive ` then `left` then Enter executes `:archive left`. Fuzzy prefixes (filter-only, not an exact command) do **not** append.

CMD-EXT help/argument panel (S4 state): `:archive`, `:sync`, `:extract`, `:find`, `:grep`, `:chmod`, `:du`, `:dup` and other known-argument commands enter an S4 panel after Enter — the top shows command description, the bottom lists argument candidates. Navigate with `j/k`/`↑↓`, `Enter` fills an argument, `Esc` returns to the completion list, `Ctrl-C` exits command mode. For external commands (`:!git`, etc.) rvifm attempts a light `--help`/`-h` parse for `-`-prefixed arguments; failure shows "no argument info" — coverage is best-effort. Arguments are text-fill only, no semantic validation.

IME auto-switching (on by default via `[ui] command_mode_force_ascii = true`): entering command mode switches to English once; exiting restores the prior IME state. Command mode is **excluded** from the 1-second periodic English fallback — Chinese users can manually switch inside command mode without being interrupted. Implemented on Linux only: it uses the existing `fcitx5-remote` / `fcitx-remote` / `ibus` commands; missing tools silently degrade and don't block command mode. On Windows / macOS this switching is a no-op. Set `false` to disable.

External command lines (with arguments/paths) are written to the frecency `cmd` topic; `rvifm cmd [query]` is a read-only selector (fzf `Ctrl+R` style). `:!`-only commands are **not** autocompleted from PATH — they come from **shell history** (full command lines). The list only records successfully executed commands, supports `dd` to remove mis-typed entries and `u` to restore them.

Configuration knobs:
- `[command] scan_shell_history = true` (default on, incremental read): full command lines as candidates, written to frecency `cmd` topic
- `[command] quote_expansion = true`: auto-quotes `%d`/`%f`/`%F`/`%D` expansions in custom commands (default false, aligns with vifm's bare variable style)

There is **no built-in `!` shortcut** — bind it yourself if needed:

```toml
[normal]
append_keymap = [
  { on = "!", run = "open_external_command_line", desc = "Open :! command line" }
]
```

## 12. Key reference

| Category | Keys |
|---|---|
| Navigation | `j/k` `↑↓←→` `l/Enter` `h` `gg/G` `Ctrl-d/u` `..` |
| Focus/view | `Tab` `w`/`:view` `S` `:sort` `:tree` `:colorscheme` `Ctrl-G` |
| Search | `/` `n/N` `={glob}` `f/F{ch}` `:find` `:grep` |
| Selection | `v` `t` `:select` `:unselect` `:tag` |
| File ops | `yy` `p/P` `dd` `DD` `u` `cw` `:rename` `:copy` `:move` `:link` `:mkdir` `:touch` `:mk` `y/yn/yf/yc` |
| Jumping | `o` `:j/:J` `:recent` `'{ch}` `m{ch}` `:bmark` family `:cmdmark` |
| Tabs/history | `:tabnew` `gt/gT` `:tabmove` `:histprev` `:histnext` `:history` |
| Archives/compare/jobs | `:archive` `:compare` `dp/do` `:jobs` `:trash` |
| Remote | `:remote` |
| Other | `s` (shell) `:!<cmd>` `gi` `:q` `:help` `Esc` |

## 13. Command reference

| Command | Purpose |
|---|---|
| `:cd` `:mkdir` `:touch` `:mk` | directory/file creation and navigation |
| `:rename` `:copy` `:move` `:link` | rename / copy / move / hard link |
| `:archive` `:extract` `:compare` | archive creation (format inferred from name/checksum=...) / extract to opposite or target pane / directory comparison |
| `:find` `:grep` | recursive search / content search |
| `:select` `:unselect` `:tag` | batch selection and tag operations |
| `:bmark` `:bmarks` `:bmgo` `:delbmarks` `:keyword` | bookmark family |
| `:tabnew` `:tabclose` `:tabmove` | tab management |
| `:sort` `:tree` `:view` `:colorscheme` | view control |
| `:remote` | SFTP remote |
| `:jobs` `:trash` `:file` `:history` | jobs / staging area / detail info / directory history |
| `:!` `s` `gi` | external command / shell / git TUI |
| `:q` `:help` | quit / help (in-app searchable viewer) |

Troubleshooting: for unusable image previews check terminal graphics protocol and font (§1); PDF visuals fall back "text extraction → rasterization (`pdf-visual`) / external tools → hint"; privilege escalation applies to a single write (`sudo -A`, cancelled operations leave state unchanged).

---

## Later additions (detailed)

### M99 Narrow / mobile terminals
- Width < `[ui] narrow_threshold` (default 80) auto-switches to a single column — rotates in real time; single column shows the focused pane's content, title annotated `[left]`/`[right]`.
- `[ui] narrow_list_mode = "filename"` (default) shows only filenames; `"detail"` adds a second line with `size · date`.
- Extremely narrow terminals (< 30 columns or < 6 rows) show a readable hint; `[ui] icons = false` downgrades icons to plain `[D]`/`[F]` markers.
- Termux users: enable `termux-open` rules in `opener.example.toml` to route opens through Android.

### M100 Tutor narrow display
- On narrow terminals (< `[ui] narrow_threshold`) the `:tutor` module list uses a full-width dialog showing only `progress · id · name` (description omitted); footer simplified to `j/k Enter / q`.
- The tutor session panel collapses to a single column on narrow screens (right-side count column and separators removed); "Mastered x/y" merges into the footer; panel height capped at 8 lines. Wide-screen layout is unchanged.

### M104 New commands
- Git integration: `:log`, `:blame`, `:stash`, `:branch` — available inside git repositories; non-repo paths get a readable hint; write operations require confirmation.
- File maintenance: `:split` splits files by size, `:join` merges split files, `:undolist` inspects the undo stack.
- Diagnostics: `rvifm doctor` prints version, config paths, theme, and remote dependency snapshots without modifying files.
- All are in `:` completion and `:help`, with corresponding tutor modules.

### M106 Git diff (removed in M109)
The built-in `:diff` overlay was fully removed in M109 — use `gi`/`:gi` with an external git TUI instead.

### M107 Frecency refinements
- The `:o` search prompt is now an inline input field (highlighted background + full-width underline + blinking cursor); Normal mode shows `[filter ...]`. `Tab` only switches focus after `w` has opened a preview.
- `d`/`dd`/`r` all open a confirmation prompt (`y` to execute); Normal mode is navigation-only — press `/` to re-search.

### M108 Image preview behavior
- `:view` always renders images directly (it's meant for viewing). Frecency Normal mode with `w`: images show metadata only (size/format, no rendering), other file types show their content directly — keeps navigation fast. Press `Tab` to enter full preview (for finding files, not viewing). This differs from `:view`'s `w` (toggle viewer on/off).

### M110 Directory git aggregate badges
- When `[ui] git_column` is enabled, directory entries show aggregate badges like `M3` (count of changed entries inside that subdirectory, using the current git status cache — no recursive queries into child dirs).

### M111 Frecency preview navigation
- When preview is focused, `j/k` scrolls preview content, `Ctrl+J/K` switches list entries (preview follows), `/` enters preview search with live highlighting, `n/N` jump hits. Consistent with `:view` preview navigation. `zM` toggles preview maximize/half; `zz` centers list viewport, `zt`/`zb` scroll viewport.
- Markdown previews in `:view` wrap to preview width; `G` jumps to the end.

### M112 Command completion
- `:` completion is fzf-style with a bordered panel: a top `>` input line, `↑/↓` navigating candidates; Normal mode adds `v` for visual selection; external command candidates can be removed with `dd` (two-step confirm) and restored with `u`.

### M117 Image preview refinements
- Images center both axes in the preview pane; small images keep their native size, large ones scale proportionally to fit fully. Scaling uses Lanczos3 for clarity; pre-scale limit is `[preview] image_max_side` (default 1600).
- Decodes exceeding 5 seconds show a timeout hint; decode failures show the error and auto-retry shortly after.

### M121 Preview Vim Normal mode
Press `w` to open the opposite-pane preview — focus stays in the list. After `Tab` enters the preview pane, keys behave like Vim Normal mode: `zM` maximizes, `yy`/`v`/`V` copy text, `/` searches live. `w`/`Esc` closes the preview and returns to the list. `:view`/`w` renders images fully; frecency image `w` shows metadata only. Full state × key × result matrices and the three-segment status line `N/M` appear in `VIEW-CONTRACT.md`.

### M123 Command mode
`:` enters internal command completion, `:!` enters external command history; `Tab`/arrows navigate, `Enter` fills (auto-space for concrete command names), `Ctrl-Enter` executes directly; commands with known arguments open an S4 argument panel after Enter (see §11.5); `Esc` transitions search → Normal → exit; `Ctrl-C` cancels immediately. In Normal, `v` enters Visual, `t` tags, `dd`/`d` remove external history entries, `yy` copies (internal commands cannot be deleted). Full state matrix in `COMMAND-CONTRACT.md`.

### M124 Three-segment status line
Status line layout (left → right): `[mode/hint]` · elastic whitespace · `[focused pane file info group]`. The right group is right-aligned overall, with fields ordered `filename · size · date → rwxr-xr-x owner → N/M`, separated by `·`. Focus switches → the right group shows the corresponding pane's current entry.

Column width degradation (priority order): date shortens to `MM-DD HH:mm`, then filename truncates at tail (extension preserved), then rwx/owner and `N/M` compress. Both panes share identical date formatting; size and date columns are right-aligned so long filenames don't crowd them.

## TUTOR-BADGE visual spec (2026-12-02)

### Rank badge strip
Eleven ranks render as themed background blocks spaced with one space each, order: **入门 → 炼气 → 筑基 → 金丹 → 元婴 → 化神 → 炼虚 → 合体 → 大乘 → 渡劫 → 真仙**. Color progression pulls from theme tokens (falls back to standard tokens/palette when the theme doesn't provide custom ones): 入门 `text.muted` → 炼气 `accent.deep` → 筑基 `accent.tertiary` → 金丹 `accent.primary` → 元婴 `success` → 化神 `blue_dim` → 炼虚 `accent.secondary` → 合体 `orange_dim` → 大乘 `yellow` → 渡劫 `error` → 真仙 `accent.gold`/`accent.bright`.

### State distinctions
- **Achieved**: theme-color background + contrast-selected foreground
- **Current rank**: theme-color background breathing between 80–100% luminance **and** text foreground shimmer/sweep
- **Not yet**: gray background + gray text

### Contrast-driven foreground
Foreground is chosen per-badge from black/white based on background luminance (`luminance > 0.5` → black text, else white) — never hard-coded per rank. Dark ranks (渡劫/合体/化神) → white text; light ranks (真仙/大乘/金丹) → black text. Auto-adapts to light vs dark themes on theme switch.

### Wrapping and degradation
On narrow terminals the strip wraps by entire blocks (rank names are never truncated): 80 cols → 1 line, 60 cols → 2 lines; extremely narrow (< 40 cols) shows only the current rank plus one before and one after, with `…` filling the middle. Total progress-zone height = actual badge-strip rows + info line (1) + shortcut line (1) — no fixed blank rows reserved.

### Info line
`Rank name · sub-stage · modules N/M · functions N/M · percentage` (spaces removed on narrow screens to prevent overflow).

### Animation toggle
`[tutor] animation = false` or the `NO_COLOR` environment variable makes the badge strip static (no breathing, no shimmer), but foreground still follows the contrast rule. Right-side three-line hints and the info line remain unchanged.

### Tutor session right-side hints
Under "Mastered progress N/M", three left-aligned muted-foreground lines: `[Ctrl+Y] Master`, `[Ctrl+N] Not yet`, `[Ctrl+Q] Quit`; narrow screens merge them into a single column. The bottom shortcut line shows only `j/k=select` and similar navigation hints — no duplication.

### Dialog backgrounds
All tutor module reset-confirmation dialogs and tutor lists/panels/status bars clear first, then fill with themed surface/bg; borders use the theme's focused color. No user configuration needed (a bugfix, not a new option).

---

For full behavior matrices see `VIEW-CONTRACT.md`, `SEARCH-CONTRACT.md`, `COMMAND-CONTRACT.md` and `STATUSLINE-CONTRACT.md` (Chinese canonical). Rationale lives in `NOTES.md`.

## Recent additions (v1.7.0+)

- **Android/Termux native PIE**: the `aarch64-linux-android` release target produces an ET_DYN/INTERP binary with 16KB-page alignment; Android/Termux defaults to halfblocks image preview (`RVIFM_IMAGE_PROTOCOL_QUERY=1` opts back into protocol query).
- **Command-line UX**: in-memory cmd-frecency snapshot (no redb replay per keystroke); S4 `Enter` executes the typed line when no argument candidate is selected, and `Ctrl-Enter` always executes; `fish_history` is read live; `rvifm init` exposes `jr` with `Ctrl-T`/`Ctrl-R` binding-conflict warnings; `rvifm cmd` toggles frecency ↔ reverse-chronological order with `M`/`Ctrl-R`.
- **Runtime i18n (I18N-RT / I18N-CMD / I18N-TRANSLATE)**: `rust-i18n 4.2.4` embeds TOML locale resources; `:lang [zh-CN|en-US|auto]` hot-switching with `locale.toml` persistence, env inference and Chinese fallback as described in §11; `en-US` now covers all 14 modules / 154 tutor items.
- **Tutor coverage (TUTOR-COVER)**: 14 modules / 154 items, 64/68 commands (94.1%); newly taught behaviors include search-view states, `zc` folding, mouse and multiselect, command S4 args and built-in variables, Visual/tag/J/K and post-delete cursor positioning, archive index status columns, Recent `M` sorting, viewer drag-select/soft-wrap, mode-name meanings, `:docker` and `:thumbs`.
- **Remote list & phone access (REMOTE-LIST / PHONE-REMOTE)**: `:remote` configuration list with `S` sorting, centered `e`/`p` form, `yy`/`yf`/`d`/`dd`/`u`, inline connecting transition and `:remote user@ip` temp entries; auto-discovered `adb` VFS (with `adb push` writes) and Linux GVfs `mtp` mounts; see §10 and `REMOTE-CONTRACT.md` §14.
- **Statusline & message cleanup (SORT-HINT-CLEAN / MSG-TTL)**: removed the persistent middle `[sort: ...]` hint; right statusline shows the focused pane's multi-field sort (`name↑,ext↓`), and transient messages auto-clear after ~3 seconds or on focus/tab change.
