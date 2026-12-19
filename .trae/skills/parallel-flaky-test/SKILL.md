---
name: parallel-flaky-test
description: Diagnose and fix Rust parallel cargo test flaky failures from process-global state races. Use when single-threaded tests pass but parallel runs intermittently fail.
---

# 测试并行 flaky（全局态竞态）排查与修复

rvifm 多次出现「`cargo test -- --test-threads=1` 全绿、但不带该 flag 的并行 `cargo test` 偶发失败同一测试」的 flaky，根因都是**进程级全局可变状态**被并行读写。本 skill 固化这类问题的排查-修复套路。

## 判定是否为全局态竞态（先排除其他可能）

- 单线程全绿、并行偶发挂同一测试（常是颜色/样式/计数类断言）。
- 失败断言常涉及「读到的色值/背景/计数 ≠ 预期」，且失败测试名每次可能略不同。
- `git stash` 后并行复跑：在「干净 HEAD」上该 flaky 也存在 → 非本次改动引入。

若上述全成立，基本是全局态竞态。

## 典型根因模式

全局可变状态被并行线程读写，写者与读取者未串行：

1. **全局样式/主题态**：`theme::ACTIVE`（`RwLock<Option<..>>`）。写者 `set_builtin` / `activate` / `set_user_theme_from`；读取者 `statusline_badge_style()` / `selected_row_style()` 等渲染测试直接断言 `.bg` / `.fg`。
2. **全局存储/环境**：redb store 路径、`HOME`/config 注入、trash 状态等测试用全局 `RwLock`（如 `STORE_TEST_LOCK`）。
3. 写者已持锁，但**读取者从未持锁**——这是最常见的缺口。注释里可能早已声明「须共用某 LOCK」，但没落地。

## 排查步骤

1. **先定位失败测试**：`cargo test 2>&1 | grep -E "panicked at|test result: FAILED"`，多跑几次（`for i in 1..5`）确认稳定挂哪一个/哪几个。
2. **确认是读取者还是写者**：
   - 读取者失败 = 它读了主题/样式敏感值但没持锁。
   - 写者失败 = 它改全局态但没持锁，被别的读取者/写者干扰。
3. **找全局态与既有锁**：`grep -rn "static.*LOCK\|RwLock\|static.*ACTIVE" src/`；看该全局态对应的测试是否已有约定锁（如 `theme::TEST_LOCK`、`STORE_TEST_LOCK`）。
4. **核对谁漏锁**：列出所有「改该全局态」的写者测试 + 所有「断言该全局态敏感值」的读取者测试，逐一核对是否持同一把锁。

## 修复套路（按优先级）

1. **优先让读取者/写者补同一把既有锁**，而非改架构。全局态是既有设计时，缺锁通常是唯一缺口。
   - 读取者顶部加：`let _guard = <crate>::<THE_LOCK>.lock().unwrap_or_else(|e| e.into_inner());`
   - 写者同样补该锁（漏锁的写者是另一类常见缺口）。
   - `unwrap_or_else(|e| e.into_inner())` 防止中毒锁直接 panic。
2. **不要为了消 flaky 去改生产代码的全局态架构**——那是独立重构，风险远大于补锁。
3. 若某测试既改全局态又读敏感值，确保它持锁期间不与其他持锁测试并发（锁本身已保证）。

## 验证（必须）

- 修前记录 flaky 频率（如「5 次挂 3 次」）；修后**并行** `cargo test --lib` 连跑 ≥5 次全绿才算收掉：
  `for i in 1 2 3 4 5; do cargo test --lib 2>&1 | grep -E "test result: FAILED|test result: ok" | tail -1; done`
- 仍跑单线程全量 + `fmt --check` + `clippy -D warnings` + `build`。
- 同步更新 `docs/NOTES.md`（根因与修法 WHY）、`docs/TASKS.md`（登记任务）、`docs/STATE.md`（当前阶段/任务/下一步锚点），并按 AGENTS §3 提交流程走 harness_check 与 CI 核对。

## 已知先例

- CI-FIX-6（2026-12-08）：`sl3seg_input_modes_render_three_segments` 读 `statusline_badge_style().bg` 未持 `theme::TEST_LOCK`；写者 `user_theme_discover_load_and_activate` 漏同一把锁。两端补锁后并行 5/5 全绿。
- STREAM/TRASH 测试分别用 `STORE_TEST_LOCK` 等串行化 redb / trash 全局态。
