<!-- Translated from docs/COMPARISON.md @ b5b7cf0, version 1.7.0 -->

[中文](COMPARISON.md) · [English](COMPARISON.en.md) ｜ [用户手册](GUIDE.md) · [User Guide (EN)](GUIDE.en.md)

> **Derived view**: [COMPARISON.md](COMPARISON.md) (Chinese) is canonical. This English file translates the feature self-assessment and summarizes the same-machine performance appendix; exact measurement tables remain in the Chinese document.

# Feature coverage self-assessment

> This is an **rvifm-side capability inventory**, not a third-party benchmark. Every row is backed by SPEC / TASKS / code in this repository.
> Competitor versions (vifm / ranger / yazi / Total Commander / Double Commander) are **not tracked in real time**, so no `●` / `◐` / `○` competitor rating columns are listed; consult each project's official docs for comparisons.
> The "Performance comparison" appendix at the end of the Chinese document is a separate same-machine measurement from 2026-12-06, not part of the feature self-assessment.

## Legend

- `●` Native and complete: available by default, no external CLI tools or services required.
- `◐` Partial / external: explicit simplification, or capability delegated to an external tool.
- `—` Deliberately out of scope: product boundary, not a missing feature.

**Total: 18 of 22 categories natively supported, 2 partial/external, 2 deliberately out of scope.**
No percentage is computed — category weights are human-chosen and percentages imply false precision.

## Item-by-item inventory

| Category | rvifm | Basis | Notes |
|---|---|---|---|
| Dual pane / tabs / named tabs | ● | M14, M53; VIEW-CONTRACT | Each tab owns Location / cursor / scroll / search / sort; focused pane handles navigation and writes |
| Three search entries (`o` / `O` / `:grep`) | ● | SEARCH-CONTRACT, M55, M38-1 | `o` frecency jump; `O` recursive filename find; `:grep` content search; results remain navigable virtual lists with preview and `dd` / `:tag` batch ops |
| Archive browsing | ● | M7, M26-3, M34-6, M39-3, M46-9, ARCHIVE-REFACTOR | Built-in read-only VFS: zip / tar family / 7z / rar / iso / deb; never writes archive members |
| Archive creation | ● | M26, README "Archive creation" | zip / tar / tar.gz / 7z built in; rar / cab / lzh / tar.xz family via external CLI; md5 / sha256 checksum files |
| Archive extraction to disk | ● | M37-2, M93-5 | Selected or all, zip-slip protection, job-based, per-member `u` undo |
| Icons and themes | ● | M9, M34 | `devicons` + `opaline` compiled in; built-in themes + `snowwhite`; no vifm plugins |
| Image preview (terminals without graphics protocols) | ● | AUDIT-2, M85, M117 | `ratatui-image` protocol probe; native protocol → unconditional halfblocks → optional character-art tool |
| Text / large text / hex viewing | ● | M61, M83, M39-1 | mmap viewport + cross-frame highlighting; binaries open hex viewer (offset jump, ASCII gutter) |
| Zero-config file opening | ● | AUDIT-7, M45-3 | System opener by default; TOML layering rules; executables show a hint instead of auto-executing |
| Frecency jump and `pick` / `record` | ● | M8, AUDIT-1, AUDIT-3 | `redb` events / snapshot / meta tables; `pick` read-only, `record` sole writer; preview shared with TUI |
| Path marks / bookmarks | ● | M25-2 | `m<char>` / `'<char>` share frecency persistence with keyword bookmarks; ranked by score |
| Remote browsing and writes | ● | M19–M20, M22, M103, FTP-WEBDAV, REMOTE-LIST, PHONE-REMOTE | SFTP + FTP / WebDAV over `RemoteFs`; ProxyJump, agent, known_hosts checks, auto-reconnect; remote configuration list; phone adb VFS (incl. `adb push` writes) and direct Linux GVfs MTP mount access |
| Resumable transfers | ● | M36-6, M91-3 | `.part` + `.part.meta` (offset / total / src mtime / 4KB header SHA-256); `write_range` resume, checksum mismatch restarts, atomic rename on completion |
| Recoverable deletes and global undo | ● | M2, AUDIT, `u` | Deletes go to in-app staging / trash; global undo stack records tab and path for cross-tab `u` |
| Batch ops and structured rename | ● | M3, M24, M37-1, M95-5 | `v` selection / `t` tags; `:rename` multi-mode; batch chmod; `:split` / `:join` |
| Maintenance command group | ● | M37, M92, M93 | `:chmod` / `:du` / `:dup` three-stage (size → first 64KB → full SHA-256, inode dedup + DupView) / `:checksum md5\|sha256 + verify` / `:sync` three strategies / `:extract` job |
| Directory compare and result actions | ● | M24, M29 | `:compare` byname / bycontents (SHA-256); `dp` obtain, `do` delete (recoverable) |
| Guided tutor (interactive self-check list) | ● | M42, M43, M56, RANK-DOC | 14 modules / 154 items; transparent passthrough, mistake notebook, stable-ID persistence, cultivation-realm progress; auto-entered on first launch with no config |
| Background jobs and transfer queue | ◐ | M28, M90, M103 | `:jobs` six states + pause / resume / retry; queue runs in background, but pause / cancel do not interrupt in-flight IO (`RemoteFs` ownership constraint, see NOTES M103) |
| Git integration | ◐ | M25-6, M69–M72, M109, GI-MIGRATE | Async status column, branch / diff summary, `:gi` / `gitui` delegated to an external TUI; built-in `:diff` removed |
| Plugin system | — | AGENTS §5.1, README "Non-goals" | Deliberately not implemented: TOML config, keybindings to built-in Actions; no Vim script engine |
| Built-in Git diff / hunk discard | — | M109, SPEC M109 | Actively removed and delegated to `gi`; scope reduction, not an inability |

## Maintenance rules

- When capability boundaries change, update this table, SPEC / TASKS and the README summary together; do not copy the self-assessment back into README.
- Do not add competitor `●` / `◐` / `○` rating columns: reference versions cannot be verified, and a mismatched self-assessment column would undermine the whole table.
- Do not report coverage percentages; only "N native / M partial or external / K deliberately out of scope".
- Performance figures must state **environment, version, method, sample**; unavailable data is marked "not measured" with a reason, never estimated.

## Performance appendix (summary)

The Chinese [COMPARISON.md](COMPARISON.md) contains the full 2026-12-06 same-machine measurement appendix (Windows Server 2016, `x86_64-pc-windows-msvc`, vifm 0.14.5 `w64-se` vs rvifm 1.6.0): release archive size, compressed/uncompressed totals, cold-start medians (3 warmups + 20 samples × 2 rounds), and 100k-entry / search benchmarks. The remote sandbox virtualizes file I/O, so directory-load absolute values are recorded only as method/raw values and are **not** published as performance conclusions; cold start and binary size are the most reliable figures. All tables and caveats remain Chinese-only.
