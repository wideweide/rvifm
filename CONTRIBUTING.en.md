<!-- Translated from CONTRIBUTING.md @ b5b7cf0, version 1.7.0 -->

[中文](CONTRIBUTING.md) · [English](CONTRIBUTING.en.md) ｜ [README](README.en.md) · [User Guide (EN)](docs/GUIDE.en.md)

# Contributing to rvifm

rvifm uses a **harness-driven workflow**: requirements, decisions, tasks and acceptance are pinned in repository docs; chat logs and external conversations are not the source of truth. This file is a concise entry point for human contributors. The authoritative protocol is [AGENTS.md](AGENTS.md) (Chinese), requirements are in [docs/SPEC.md](docs/SPEC.md) / [docs/SPEC.en.md](docs/SPEC.en.md) (summary), and the current task queue is [docs/TASKS.md](docs/TASKS.md).

## 1. Development environment

- Rust (edition 2024; CI covers `ubuntu-latest`, `windows-latest` and `macos-latest`).
- VS Code + `rust-analyzer` is recommended, or CLI + any editor.
- Local gate uses `scripts/l0.sh` throughout (isolated HOME, `CARGO_INCREMENTAL=0`, `-j 4`, tests with `--test-threads=1`):
  - Foreground: `scripts/l0.sh`; background: `scripts/l0.sh --bg` + `scripts/l0.sh --status`; if only `docs/*.md` changed and the code tree is unchanged relative to the last green full L0, `scripts/l0.sh --doc-only` suffices.
  - For iteration, `CARGO_INCREMENTAL=0 cargo test -j 4 --lib <filter>` gives a fast targeted check — **not** valid as a commit basis.
- Tests must isolate host environment variables (`HOME`, `TMUX`, `STY`, `EDITOR`, `SHELL`, `NO_COLOR`, etc.). CI has no TTY; TUI rendering uses `ratatui::TestBackend`.
- Development and `cargo test` use `frecency_data_dir()` (default `rvifm-dev` or `RVIFM_DATA_DIR`) to avoid contending for production `frecency.redb`.

## 2. Pre-commit gate (L0, all must pass)

1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings` on the current platform
3. `cargo build`
4. `cargo test`
5. Verify the binary with at least `--version` / `--help`
6. Corresponding `docs/ACCEPTANCE.md` items pass
7. `scripts/harness_check.py` (16 rules) passes
8. `docs/TASKS.md` and `docs/STATE.md` are updated

After L0 passes, commit as `<task-id>: <summary>` (e.g. `I18N-NAV-1: add bilingual README links`) and `git push`. L1 remote CI runs asynchronously and does not block the next task, except for platform-sensitive changes (`#[cfg(unix)]` / `#[cfg(windows)]` / `target_os` / CI workflow), which must wait for L1 results.

## 3. Tasks and documentation-first

- Take the first unchecked task in `docs/TASKS.md`; one task, one commit per round.
- **Documentation first**: new/changed behavior updates `docs/SPEC.md` or the relevant `docs/*-CONTRACT.md` and records WHY in `docs/NOTES.md`; pure bug fixes first write reproduction and root cause into NOTES. Doc updates and task registration do not count as adjacent work.
- On completion, check off TASKS and update `docs/STATE.md` (interruption-recovery anchor) and ACCEPTANCE. Three consecutive rounds without passing acceptance → mark `deferred` in TASKS/NOTES and move on.
- Distill external proposals per AGENTS §8: REQ→SPEC, CUT→SPEC OUT_OF_SCOPE + NOTES, WHY→NOTES, SEQ→PLAN/TASKS, HOW→ACCEPTANCE; never copy full chats into docs.
- Before starting, run `git status --short` and `git log -5 --oneline` to sync upstream commits.

## 4. Hard constraints at a glance (full list in AGENTS §5)

- Project / crate / binary name is uniformly `rvifm`; it references vifm's interaction model, not a fork or behavioral parity.
- Marks are implemented on frecency redb (no separate store); `t` (tag) is distinct from marks and must stay.
- No Vim script engine, plugin system, FUSE / archivemount, fzf / SQLite, embedded video playback; archives are read-only with no nested recursion.
- `pick` is strictly read-only; `record` is the sole write entry; no background daemon or timers.
- Declarative action-driven keymaps aligned with vifm (`yy`/`P`/`p`/`dd`), with `PutMove` and `PutCopy` as separate Actions; TOML layers `prepend_keymap` / `append_keymap` / `keymap`.
- Image preview goes through `ratatui-image` protocol probing and halfblocks fallback, with no hardcoded terminal branches; system opener by default, executables show a hint instead of auto-executing.
- Multi-tab is core from M1; undo stack is global with `UndoableOp` recording tab and path; deletes prefer recoverable paths.

## 5. Documentation and translation

- **Chinese is the sole source of truth**; `README.en.md`, `GUIDE.en.md`, `CHANGELOG.en.md`, `docs/COMPARISON.en.md`, `CONTRIBUTING.en.md`, `docs/SPEC.en.md` and `docs/CONTRACT-MATRICES.en.md` are derived English translations, not acceptance bases. Each has a `Translated from @ <hash>, version <x.y.z>` header checked by `harness_check.py` R16.
- Agent execution protocol docs (AGENTS / PLAN / TASKS / ACCEPTANCE / STATE / NOTES / REVIEW) are not translated; `docs/JOURNEY.md` and `docs/AI-COST-CASE.md` are outside Agent read/write scope.
- Runtime UI localization uses `locales/<domain>.<locale>.toml`: default `LC_ALL`/`LANG` > `zh-CN`, `:lang [zh-CN|en-US|auto]` hot-switching with persistence in `locale.toml`, and missing keys falling back to Chinese. Adding a language requires only new resource files, no code changes (`en-US` currently covers all 14 modules / 154 tutor items).
- No automatic releases: version bump, tag, GitHub Release and crates.io publish happen only on explicit user instruction.
