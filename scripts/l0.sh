#!/usr/bin/env bash
# BUILD-OPT-2：L0 本地门禁封装（见 AGENTS §6.1 / NOTES「BUILD-OPT」）。
#
# 用法：
#   scripts/l0.sh            前台执行完整 L0，退出码即门禁结果
#   scripts/l0.sh --bg       代码冻结后后台执行完整 L0（结果写 target/l0.rc）
#   scripts/l0.sh --status   提交前核对后台 L0 结果（非 0/缺失 = 不得提交）
#   scripts/l0.sh --doc-only 纯 docs/*.md 改动的文档门禁（§6.1 例外）
#
# 后台模式护栏：启动后禁止任何其它 cargo/rustc 命令与 src/ 改动；
# 提交前必须 `scripts/l0.sh --status` 返回 0，否则门禁作废、重跑。
# BUILD-OPT-3：全步与迭代固定同一 opt1 profile + CARGO_INCREMENTAL=0 + -j 4，
# 不切换 opt0（避免 fingerprint 抖动与巨 crate 反复重编）。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
TARGET_DIR="$ROOT/target"
LOG="$TARGET_DIR/l0-last.log"
RC="$TARGET_DIR/l0.rc"
PID_FILE="$TARGET_DIR/l0.pid"
mkdir -p "$TARGET_DIR"

orig_home="$HOME"
rustup_home="${RUSTUP_HOME:-$orig_home/.rustup}"
cargo_home="${CARGO_HOME:-$orig_home/.cargo}"
tmp_home=""
cleanup() {
    if [[ -n "$tmp_home" && -d "$tmp_home" ]]; then
        rm -rf "$tmp_home"
    fi
}
trap cleanup EXIT

run_gate() {
    echo "=== L0 $(date -Iseconds) ==="
    cargo fmt --check
    cargo clippy --all-targets -j 4 -- -D warnings
    cargo build -j 4
    CARGO_INCREMENTAL=0 cargo test -j 4 -- --test-threads=1
    "$TARGET_DIR/debug/rvifm" --version
    "$TARGET_DIR/debug/rvifm" --help > /dev/null
    python3 scripts/harness_check.py .
    echo "=== L0 PASS $(date -Iseconds) ==="
}

run_doc_only() {
    # 例外仅限 docs/ 下的 Markdown 改动；内嵌资源（src/app/help.txt、src/tutor/）、
    # assets/、Cargo.*、CI、scripts/ 一律不走本分支。
    local bad
    bad="$(git status --porcelain | awk '$2 !~ /^docs\/.*\.md$/ { print $2 }')"
    if [[ -n "$bad" ]]; then
        echo "非纯 docs/*.md 改动，必须执行完整 L0：$bad" >&2
        exit 2
    fi
    if [[ ! -x "$TARGET_DIR/debug/rvifm" ]]; then
        echo "缺少已构建的 rvifm 二进制，请先执行完整 L0" >&2
        exit 2
    fi
    echo "=== L0 DOC-ONLY $(date -Iseconds)（复用最近一次全量 L0）==="
    cargo fmt --check
    python3 scripts/harness_check.py .
    "$TARGET_DIR/debug/rvifm" --version
    "$TARGET_DIR/debug/rvifm" --help > /dev/null
    echo "=== L0 DOC-ONLY PASS $(date -Iseconds) ==="
}

write_rc() {
    local code="$1"
    printf '%s\n' "$code" > "$RC.tmp"
    mv -f "$RC.tmp" "$RC"
}

bg_run() {
    if [[ -f "$PID_FILE" ]] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
        echo "后台 L0 已在运行（pid $(cat "$PID_FILE")）；勿并发 cargo，先 --status" >&2
        exit 2
    fi
    rm -f "$RC"
    setsid nohup bash "$0" --run > "$LOG" 2>&1 < /dev/null &
    echo "$!" > "$PID_FILE"
    echo "后台 L0 已启动（pid $!），日志 $LOG，结果 $RC；期间禁止其它 cargo 与 src/ 改动"
}

status_check() {
    if [[ ! -f "$RC" ]]; then
        echo "L0 未完成或结果缺失（不得提交）；日志 $LOG" >&2
        tail -n 20 "$LOG" 2>/dev/null || true
        exit 1
    fi
    local code
    code="$(cat "$RC")"
    tail -n 6 "$LOG"
    if grep -qE '^error(\[|:)|^test result: FAILED' "$LOG"; then
        echo "L0 日志含失败记录，不得提交；日志 $LOG" >&2
        exit 1
    fi
    if [[ "$code" != "0" ]]; then
        echo "L0 失败（rc=$code），不得提交；日志 $LOG" >&2
        exit "$code"
    fi
    echo "L0 PASS（rc=0）"
}

case "${1:-}" in
    --bg)
        bg_run
        ;;
    --status)
        status_check
        ;;
    --doc-only)
        tmp_home="$(mktemp -d)"
        export RUSTUP_HOME="$rustup_home" CARGO_HOME="$cargo_home" HOME="$tmp_home"
        export CARGO_INCREMENTAL=0
        run_doc_only 2>&1 | tee "$LOG"
        ;;
    --run)
        tmp_home="$(mktemp -d)"
        export RUSTUP_HOME="$rustup_home" CARGO_HOME="$cargo_home" HOME="$tmp_home"
        export CARGO_INCREMENTAL=0
        # 子 shell 内保持 set -e，避免外层 set +e 吞掉门禁失败。
        set +e
        ( set -e; run_gate ) 2>&1 | tee "$LOG"
        code="${PIPESTATUS[0]}"
        write_rc "$code"
        exit "$code"
        ;;
    "")
        tmp_home="$(mktemp -d)"
        export RUSTUP_HOME="$rustup_home" CARGO_HOME="$cargo_home" HOME="$tmp_home"
        export CARGO_INCREMENTAL=0
        run_gate
        ;;
    *)
        echo "用法：$0 [--bg|--status|--doc-only]" >&2
        exit 2
        ;;
esac
