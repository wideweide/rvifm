#!/usr/bin/env bash
# rvifm frecency 集成安装（FRE-4；契约 docs/FRECENCY-CONTRACT.md §3.6/§4）。
# 只做一件事：把 `eval "$(rvifm init <shell>)"` 注册进用户 rc 文件 + 自检。
# 不拷贝脚本、不探测 sqlite3、不碰 vifmrc、不自动注册 Neovim（手动 source lua）。
#
# 用法：bash install.sh [--dry-run] [bash|zsh|fish]

set -euo pipefail

DRY=0
SHELL_NAME="bash"
for arg in "$@"; do
    case "$arg" in
        --dry-run) DRY=1 ;;
        bash|zsh|fish) SHELL_NAME="$arg" ;;
        *)
            echo "用法: $0 [--dry-run] [bash|zsh|fish]" >&2
            exit 2
            ;;
    esac
done

# 自检：rvifm 在 PATH 且 list 子命令可用（不写库）。
if ! command -v rvifm >/dev/null 2>&1; then
    echo "install: 未找到 rvifm，请先安装并确认 PATH" >&2
    exit 1
fi
rvifm --version >/dev/null
if ! rvifm list --topic dir >/dev/null 2>&1; then
    echo "install: rvifm list 自检失败" >&2
    exit 1
fi

case "$SHELL_NAME" in
    bash) RC_FILE="$HOME/.bashrc" ;;
    zsh)  RC_FILE="$HOME/.zshrc" ;;
    fish) RC_FILE="$HOME/.config/fish/config.fish" ;;
esac

if [ "$DRY" = 1 ]; then
    echo "dry-run：将在 $RC_FILE 注册 eval 行（shell=$SHELL_NAME）"
    exit 0
fi

if grep -qF 'rvifm init' "$RC_FILE" 2>/dev/null; then
    echo "install: $RC_FILE 已注册 rvifm init，跳过"
else
    printf '\n# rvifm shell 集成（eval 注册，由 install.sh 写入）\neval "$(rvifm init %s)"\n' "$SHELL_NAME" >> "$RC_FILE"
    echo "install: 已注册 $RC_FILE（重新加载或执行 source $RC_FILE）"
fi

# Neovim 集成不自动写入 init.lua（契约 §5：用户手动 source）。
if [ -d "$HOME/.config/nvim" ]; then
    SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
    echo "install: Neovim 集成请在 init.lua 手动加入："
    echo "  dofile(\"$SCRIPT_DIR/nvim-rvifm-frecency.lua\")"
fi
