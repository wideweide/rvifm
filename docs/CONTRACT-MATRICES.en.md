<!-- Translated from docs/*-CONTRACT.md @ b5b7cf0, version 1.8.0 -->

[中文](STATUSLINE-CONTRACT.md) 等 10 份契约 · [English](CONTRACT-MATRICES.en.md) ｜ [SPEC 摘要](SPEC.en.md)

# Contract State × Key Matrices (English Summary)

> **Partial translation / navigation aid**: this file summarizes the state × key matrices of the ten Chinese `docs/*-CONTRACT.md` files (VIEW / COMMAND / STATUSLINE / SEARCH / LIST / FRECENCY / ARCHIVE / DOCKER / OVERLAY / REMOTE). **The Chinese contracts are the sole behavioral source of truth** (conflict priority per AGENTS §2). English is not an acceptance basis; exact wording, exceptions and update history remain in the Chinese files.

## 1. VIEW-CONTRACT (preview / viewer)

| From | Key | To | Behavior |
|---|---|---|---|
| S0 | `w` / `:view` | S1 | Open opposite-pane preview; statusline badge stays list mode (`NORMAL` / `FRECENCY NORMAL`) |
| S1 | `w` / `Esc` | S0 | Close preview, focus stays on list (`Esc` ≡ `w`; committed `/` search clears highlight first, then `Esc` closes) |
| S1 | `Tab` | S2 | Focus moves into preview |
| S2 | `Tab` | S1 | Focus returns to list (preview remains) |
| S2 | `w` / `Esc` | S0 | Close preview, focus **explicitly** returns to list; committed viewer query clears first |
| S2 | `/` | S3 | Viewer search; `Esc` returns to S2 |
| S1 / S2 | `:thumbs` / S2 image `Enter` | S4 | Thumbnail grid (local dir with images only; readable error otherwise) |
| S4 | `Esc` / `:thumbs` | S1 | Exit grid, keep view mode |
| S4 | `w` | S0 | Close preview, clear `thumb_grid` |
| S4 | `Enter` | S2 | Open focused image in normal preview; `Enter` again returns to S4 |

S1 keys: `j/k/gg/G`, counts, `Tab`, `Esc`/`w`. S4 grid uses `h/j/k/l` and responds independently of `tab.focus`. Preview operations are gated to view mode S1–S4 (S0 triggers no decoding, PDF readiness checks or cache warmups).

## 2. COMMAND-CONTRACT (`:` command line)

| From | Key | To | Behavior |
|---|---|---|---|
| S0 | `:` / `:!` | S1 | Enter completion; badge `COMMAND` |
| S1 | `Esc` | S2 | Hide input/cursor, filter stays read-only; badge `COMMAND NORMAL` |
| S2 | `/` | S1 | Restore input box |
| S2 | `v` | S3 | Visual on completion list; badge `COMMAND VISUAL` |
| S3 | `v` / `Esc` | S2 | Exit Visual, clear selection |
| S2 | `Esc` | S0 | Exit command mode; filter text stays in input line |
| S1/S2/S3 | `Ctrl-C` | S0 | Cancel without keeping filter |
| S1/S2/S3 | `Ctrl-Enter` | S0 | Execute selected item directly |
| S1/S2 | `Enter` | S2 or execute | Input contains only command name → fill exact name + one space (enters S4 if schema exists); input already has argument text → execute typed line verbatim |
| S4 | `j/k`/`↑↓` | S4 | Navigate argument candidates; badge `COMMAND ARGS` |
| S4 | `Enter` | S2 | Fill selected argument + trailing space, or execute typed line when no candidate is selected |
| S4 | `Ctrl-Enter` | S0 | Execute typed line / selected item directly |
| S4 | `Esc` / `Ctrl-C` | S2 / S0 | Return to edit / cancel |

S2/S3 keys: `j/k/gg/G`, `v`, `t` (Visual `t` flips tags over range), `J/K`, `yy` (OSC52), `dd`/`d` (external history only), `u`. Type filters `zd` (dirs only) / `zf` (files only) are mutually exclusive per pane, additive with `=`, cleared together with `=`/committed `/` search by `Esc`. Built-in variables `%f`/`%F`/`%d`/`%D` (and quoted `%\"f` variants) expand for internal and external commands.

## 3. STATUSLINE-CONTRACT (mode-name mapping)

Three segments: `[left: focus icon ◀/▶ + mode badge] [middle: elastic space + selection/progress feedback] [right: file info]`. Mode names are **uppercase English and not translated**. Notable mappings (full table in Chinese §3): `NORMAL`, `VISUAL`, `SEARCH`, `FILTER`, `RENAME`, `VIEW`, `FRECENCY SEARCH/NORMAL/VISUAL/VIEW`, `RECENT SEARCH/NORMAL/VISUAL/VIEW`, `FIND SEARCH/NORMAL/VISUAL/VIEW`, `GREP SEARCH/NORMAL/VISUAL/VIEW`, `COMMAND`, `COMMAND NORMAL/VISUAL/ARGS`, `REPLACE`, `REPLACE CONFIRM`, `ASKPASS`, `REMOTE SEARCH/FILTER/NORMAL/VISUAL/VIEW`, `REMOTE PASS`, `REMOTE FINGERPRINT`, `DOCKER NORMAL/SEARCH/FILTER`, `HELP`. Type-filter tag appends ` · 仅目录` / ` · 仅文件` (not a new mode name). Full-screen overlays (confirm, tutor, help, jobs, trash, etc.) clear their area and do not render the three-segment statusline.

## 4. SEARCH-CONTRACT (`O` / `:find` / `:grep` results)

| From | Key | To | Behavior |
|---|---|---|---|
| S0 | `O` | S1 | Interactive live find input |
| S0 | `:find <pattern>` / `:grep <pattern>` | S2 | One-shot scan into results |
| S1 | `Enter` (with matches) | S0 | Jump to highlighted result and exit view (no match → no-op) |
| S1 | `Esc` | S2 | Enter list browsing, keep query editable |
| S1 | `Ctrl-C` | S0 | Cancel directly |
| S2 | `/` | S1 | Re-enter search with previous query |
| S2 | `w` | S2 | Toggle opposite-pane viewer |
| S2 | `Tab` | S2' | Focus viewer (only when viewer enabled); `Esc`/`w` closes back to S2 |
| S2 | `v` | S3 | Visual selection; `v`/`Esc` exits to S2 |
| S2/S3 | `:` | ignored | Command mode blocked in result list (no whitelist) |
| S2/S3 | `R` | `:replace` | Default shortcut to interactive replace |
| S2 | `Esc` | S2 → S0 | Two-stage: first clears Visual/tags, second exits |
| LiveFind | `gt`/`gT`/`Ngt` or tab click | target tab | Stash/restore per-tab LiveFind without stopping background scan |

S2 keys: `j/k/gg/G/Ctrl-d/Ctrl-u` + counts, `t` / `J` / `K`, `l`/`Enter` (locate parent + cursor or cd), `e` (edit file), `s` (shell in result dir), `gi` (git TUI), `yy` (OSC52). `zc` toggles **grep-only** folded view (file layer vs file+match lines; relative root path in folded mode; `yy` copies file path folded / match line expanded). Mouse: first left click on unfocused row highlights + previews; second click (or double-click) opens/jumps. `:find` results allow `dd`/`d` batch deletes (one undo record); `:grep` results are structurally read-only with a readable hint.

## 5. LIST-CONTRACT (shared list behavior)

- **Visual (`v`)**: anchor + range; `j/k` expands/shrinks; `Nj`/`Nk`, `Ctrl-d`/`Ctrl-u`, `gg`/`G`/`NG` extend range; `v`/`Esc` clears range but **keeps tags**; badge appends `VISUAL`, middle shows `已选中 N 个文件`; anchor uses `visual_cursor`, range uses `visual_selected`.
- **`t`**: Normal toggles tag on current item; Visual `t` exits Visual and commits range into tags (merged/deduped); cursor does not move.
- **`J`/`K`**: continuously add current + next/previous to tags and move cursor (not implicit Visual).
- **Copy**: `yy` (internal yank buffer, Visual/tags union; no cursor move), `yn` (name), `yf` (full path), `yc` (file object `text/uri-list`), `yC` (content); counts `N` supported.
- **Delete/paste cursor (LIST-CURSOR-1)**: single or batch delete positions cursor on next item after deleted block (or first above if none); paste positions on first pasted item; batch delete produces one undo record.
- **Esc two-stage**: Normal `Esc` with Visual/tags clears them first, then closes view on second press; closing/new `o` panel also clears `state.frecency_tags`.

## 6. FRECENCY-CONTRACT (redb store / `o` panel)

- **Red lines**: `pick` is read-only (no redb writes, no tick advance); `record` is the sole write entry; `events` / `snapshot` / `meta` tables; no daemon or timers; scoring via replay; compaction lazy on TUI startup or manual `rvifm maintenance compact`.
- **Recent mode (RECENT-1)**: `:recent` opens the same `o` panel in `Frecency | Recent` sort mode (default `Frecency`); Recent sorts by `last_visit` desc then score desc; `M` toggles modes in S2 Normal only (in S1 search `M` is a typed character); cursor tries to stay on same `path`; statusline badge `FRECENCY *` ↔ `RECENT *`; SortMode is session-only.
- **External actions (SA1-FOLLOWUP-1)**: in `o` Normal/Visual, `e` edits current file (new window preferred, panel stays open), `s` opens shell in result directory, `gi` launches git TUI, `Esc` is two-stage with visual/tags, and closing/new opening zeroes `frecency_tags`.

## 7. ARCHIVE-CONTRACT (read-only VFS / index)

- **Index**: one-pass indexed build for gz/xz/zst/deb (`iluvatar`), global FIFO single worker with queue (`排队等待 i/N` → `索引中 N% · 成员 M`); partial lists complete on refresh; cache key `sha256(abs path + size + mtime)` in `XDG_CACHE_HOME/rvifm/archive-index/` (500MB cap); `bz2list`/`bz2blocks` acceleration.
- **Subcommands** (`:archive-index`): `status`, `cancel <path>`, `delete <path>`, `clear` (immediately refreshes all tabs/panes and status badges), `retry [<path>]`; `Esc` cancels a pending read, not the index job.
- **Member operations (`ensure_index_then`)**: when indexing is in progress, `l`/`Enter`/`w`/`:view`/`yy`+`p` record the intent and execute automatically on completion; `Esc` cancels the intent. Streaming extraction via `ArchiveFs::copy_to` bypasses the 64MB in-memory `read` guard.
- **Status column**: fixed 2 chars after the name column — left char `○` unindexed / `…` indexing / `✓` indexed / `!` failed, right char git status; shown only when attrs column is visible.

## 8. DOCKER-CONTRACT (container list / container VFS)

- Container list is a read-only management view; non-running containers are read-only (`RemoteFs::is_read_only`), status column `●` running / `○` stopped / `◌` other, plus `U` regular / `S` sudo in `sudo`/`merge` modes; `:docker [regular|sudo|merge]` loads list, `:docker attach <name>` enters container root.
- Container list keys: `/` search, `=` filter, `S` sort dialog (`name`/`mtime`/`size`/`image`, default `name↑`, session-only), `w` read-only detail preview (with stats snapshot), `L`/`NL` logs, `s` interactive shell, `y*` copy sanitized text, `dd` stop+remove, `ds` stop, `dr`/`R` restart — destructive ops require `y`/Enter confirmation (`DockerConfirm` keeps container list visible); cancel/failure leaves TUI state unchanged.

## 9. OVERLAY-CONTRACT (overlay geometry / opacity)

Overlays use centered geometry with rounded borders and focused-color borders; popups clear their own rectangle and fill with themed surface/bg so underlying content is not obscured; full-screen overlays do not render the three-segment statusline. Confirm dialogs, tutor dialogs, `:file` menu and job/trash/queue overlays share this rule.

## 10. REMOTE-CONTRACT (remote list / phone adb & MTP)

- **Entry**: `:remote` opens the remote configuration list (S1/S2/S3/S4/F1/C1/T1); `:remote <name>`, `:remote docker://<name>` and `:remote <user>@<ip>[:port]` enter VFS directly (`user@ip` also registers an in-session `temp` row).
- **Sources & priority**: `toml` (`remotes.toml`) > `ssh` (`~/.ssh/config` bare `Host`) > `temp` (in-session) > `adb` (`adb devices` auto-discovery) > `mtp` (Linux GVfs `mtp:host=*` mounts), deduplicated by name/host; phone sources are neither persisted nor deletable as config.
- **Columns & sort**: Name (alias or IP/device name) / Source (`toml`/`ssh`/`temp`/`adb`/`mtp`) / IP (host/serial/short mount dir); default `name↑`; `S` sort dialog `n/N` name, `i/I` IP, `p/P` port, `s/S` source (lowercase ascending, uppercase descending).
- **Keys**: `/` visible-column incsearch with two-level highlights (no shrinking), `=` filter on the same columns, `S` sort, `v`/`t`/`J`/`K` selection, `w` read-only detail (`Tab` focuses it), `e` edit / `p` add centered form (Normal/Insert layers, dual save targets; phone protocols only `remotes.toml`), `yy` config snapshot / `yf` URL, `d`/`dd` delete local config with shared confirm dialog, `u` global undo, `:` blocked in S2/S3.
- **Enter via `l`/`Enter`**: SFTP/adb open a non-modal inline T1 transition (title `name:/`, first row spinner + alias + 'connecting…', background connect; `gt`/`Tab` remain available; failures show a readable error and `Enter`/`Esc`/`h` return to S2). `AdbFs` implements `RemoteFs` via the external `adb` CLI (default root `/sdcard`, `adb push` writes and trash undo). `mtp` entries open `Location::Physical(mount_path)` directly (no handshake); full mount path is shown in `w` detail `root`. Phone behavior is defined in Chinese `REMOTE-CONTRACT.md` §14.
