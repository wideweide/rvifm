#!/usr/bin/env bash
# rvifm frecency 集成安装（FRE-4/FRE-INTEG；契约 docs/FRECENCY-CONTRACT.md §3.6/§4/§5.1）。
# 自动检测 shell（bash/fish/zsh）并注册 eval/幂等行；自动安装并注册 Neovim 集成
# （存在 init.lua 时写入 marked dofile 行）；不碰旧 frecency 文件/配置，检测到冲突时跳过该目标。
#
# 用法：bash install.sh [--dry-run] [--unregister] [--uninstall] [bash|zsh|fish ...]

set -euo pipefail

DRY=0
UNREGISTER=0
UNINSTALL=0
EXPLICIT_SHELLS=()
for arg in "$@"; do
    case "$arg" in
        --dry-run) DRY=1 ;;
        --unregister) UNREGISTER=1 ;;
        --uninstall) UNINSTALL=1 ;;
        -h|--help)
            sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'
            exit 0
            ;;
        bash|zsh|fish) EXPLICIT_SHELLS+=("$arg") ;;
        *)
            echo "用法: $0 [--dry-run] [--unregister] [--uninstall] [bash|zsh|fish ...]" >&2
            exit 2
            ;;
    esac
done

if [ "$UNREGISTER" = 1 ] && [ "$UNINSTALL" = 1 ]; then
    echo "install: --unregister 与 --uninstall 不能同时使用" >&2
    exit 2
fi

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
XDG_CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"
BASH_RC="${BASH_RC:-$HOME/.bashrc}"
ZSH_RC="${ZSH_RC:-$HOME/.zshrc}"
FISH_CONFIG="${XDG_CONFIG}/fish/config.fish"
NVIM_DIR="${XDG_CONFIG}/nvim"
NVIM_INIT="${NVIM_DIR}/init.lua"
NVIM_LUA="${NVIM_DIR}/rvifm-frecency.lua"
SHELL_MARKER='# rvifm shell 集成（eval 注册，由 install.sh 写入）'
NVIM_MARKER='-- #rvifm frecency for nvim'

# 自检：rvifm 在 PATH 且 list 子命令可用（不写库）。卸载模式不需要 rvifm。
if [ "$UNREGISTER" = 0 ] && [ "$UNINSTALL" = 0 ]; then
    if ! command -v rvifm >/dev/null 2>&1; then
        echo "install: 未找到 rvifm，请先安装并确认 PATH" >&2
        exit 1
    fi
    rvifm --version >/dev/null
    if ! rvifm list --topic dir >/dev/null 2>&1; then
        echo "install: rvifm list 自检失败" >&2
        exit 1
    fi
fi

shell_rc() {
    case "$1" in
        bash) printf '%s\n' "$BASH_RC" ;;
        zsh) printf '%s\n' "$ZSH_RC" ;;
        fish) printf '%s\n' "$FISH_CONFIG" ;;
    esac
}

shell_line() {
    case "$1" in
        bash) printf '%s\n' 'eval "$(rvifm init bash)"' ;;
        zsh) printf '%s\n' 'eval "$(rvifm init zsh)"' ;;
        fish) printf '%s\n' 'rvifm init fish | source' ;;
    esac
}

shell_label() {
    case "$1" in
        bash) printf 'bash' ;;
        zsh) printf 'zsh' ;;
        fish) printf 'fish' ;;
    esac
}

# 旧独立 frecency 项目的注册痕迹（冲突则跳过，避免两套同名函数同时加载）。
shell_has_old_frecency() {
    local file="$1"
    [ -f "$file" ] || return 1
    grep -qE '(#frecency for (bash|fish)|frecency\.(bash|fish)|\.config/frecency/frecency\.)' "$file"
}

shell_registered() {
    local file="$1"
    [ -f "$file" ] && grep -qF 'rvifm init' "$file"
}

register_shell() {
    local sh="$1" rc line label
    rc="$(shell_rc "$sh")"
    line="$(shell_line "$sh")"
    label="$(shell_label "$sh")"
    if shell_registered "$rc"; then
        echo "install: $label 集成已注册于 $rc，跳过"
        return 0
    fi
    if shell_has_old_frecency "$rc"; then
        echo "install: 检测到旧 frecency 集成痕迹于 $rc，跳过 $label 自动注册（请先移除旧配置）"
        return 0
    fi
    if [ "$UNREGISTER" = 1 ] || [ "$UNINSTALL" = 1 ]; then
        echo "install: $label 未注册 rvifm 集成（$rc）"
        return 0
    fi
    echo "install: 注册 $label 集成到 $rc"
    if [ "$DRY" = 1 ]; then
        echo "  [dry-run] 追加: $SHELL_MARKER / $line"
        return 0
    fi
    mkdir -p "$(dirname "$rc")"
    if [ -f "$rc" ] && [ -s "$rc" ] && [ -n "$(tail -c 1 "$rc")" ]; then
        printf '\n' >> "$rc"
    fi
    printf '\n%s\n%s\n' "$SHELL_MARKER" "$line" >> "$rc"
}

unregister_shell() {
    local sh="$1" rc label
    rc="$(shell_rc "$sh")"
    label="$(shell_label "$sh")"
    if [ ! -f "$rc" ] || ! shell_registered "$rc"; then
        echo "install: $label 无 rvifm 注册可移除（$rc）"
        return 0
    fi
    if [ "$DRY" = 1 ]; then
        echo "install: [dry-run] 将从 $rc 移除 rvifm 注册块"
        return 0
    fi
    local tmp="${rc}.rvifm.$$"
    awk -v marker="$SHELL_MARKER" '
        $0 == marker { skip=1; next }
        skip && index($0, "rvifm init") { skip=0; next }
        { skip=0; print }
    ' "$rc" > "$tmp" && mv -f "$tmp" "$rc"
    echo "install: 已从 $rc 移除 $label rvifm 注册"
}

# Neovim：自动安装 Lua 副本并写入 marked dofile；冲突/已存在跳过。
nvim_state() {
    if [ ! -f "$NVIM_INIT" ]; then
        echo "no-init"
    elif grep -qF -- "$NVIM_MARKER" "$NVIM_INIT"; then
        echo "already"
    elif grep -qF 'rvifm-frecency.lua' "$NVIM_INIT"; then
        echo "already-ref"
    elif grep -qE '(#frecency for nvim|dofile\(.*frecency/frecency\.lua)' "$NVIM_INIT"; then
        echo "conflict"
    else
        echo "new"
    fi
}

register_nvim() {
    local state
    state="$(nvim_state)"
    if [ ! -f "$NVIM_INIT" ]; then
        # init.lua 不存在：不创建 init.lua；如 nvim 已安装/配置目录存在则安装副本并提示手动加入。
        if [ "$UNREGISTER" = 1 ] || [ "$UNINSTALL" = 1 ]; then
            echo "install: nvim 未找到 $NVIM_INIT，跳过"
            return 0
        fi
        if command -v nvim >/dev/null 2>&1 || [ -d "$NVIM_DIR" ]; then
            if [ "$DRY" = 1 ]; then
                echo "install: [dry-run] 将安装 $NVIM_LUA；未找到 $NVIM_INIT，稍后手动加入 dofile"
            else
                mkdir -p "$(dirname "$NVIM_LUA")"
                install -m 644 "$SCRIPT_DIR/nvim-rvifm-frecency.lua" "$NVIM_LUA"
                echo "install: 已安装 Neovim 集成到 $NVIM_LUA；未找到 $NVIM_INIT，请手动在 $NVIM_INIT 加入："
                echo "  $NVIM_MARKER"
                echo "  dofile(\"$NVIM_LUA\")"
            fi
        else
            echo "install: 未检测到 Neovim（$NVIM_INIT），跳过"
        fi
        return 0
    fi
    case "$state" in
        already|already-ref)
            echo "install: Neovim 集成已存在于 $NVIM_INIT，跳过自动写入"
            return 0
            ;;
        conflict)
            echo "install: 检测到旧 frecency 的 Neovim 集成痕迹于 $NVIM_INIT，跳过自动注册（请先移除旧配置）"
            return 0
            ;;
    esac
    if [ "$UNREGISTER" = 1 ] || [ "$UNINSTALL" = 1 ]; then
        echo "install: $NVIM_INIT 无 rvifm 注册可移除"
        return 0
    fi
    if [ "$DRY" = 1 ]; then
        echo "install: [dry-run] 将安装 $NVIM_LUA 并向 $NVIM_INIT 追加 marked dofile"
        return 0
    fi
    mkdir -p "$(dirname "$NVIM_LUA")"
    install -m 644 "$SCRIPT_DIR/nvim-rvifm-frecency.lua" "$NVIM_LUA"
    if [ -s "$NVIM_INIT" ] && [ -n "$(tail -c 1 "$NVIM_INIT")" ]; then
        printf '\n' >> "$NVIM_INIT"
    fi
    printf '\n%s\ndofile("%s")\n' "$NVIM_MARKER" "$NVIM_LUA" >> "$NVIM_INIT"
    echo "install: 已安装 Neovim 集成到 $NVIM_LUA"
    echo "install: 已注册 $NVIM_INIT（$NVIM_MARKER + dofile）"
}

unregister_nvim() {
    if [ -f "$NVIM_INIT" ]; then
        if grep -qF -- "$NVIM_MARKER" "$NVIM_INIT"; then
            if [ "$DRY" = 1 ]; then
                echo "install: [dry-run] 将从 $NVIM_INIT 移除 rvifm Neovim 注册块"
            else
                local tmp="${NVIM_INIT}.rvifm.$$"
                awk -v marker="$NVIM_MARKER" '
                    $0 == marker { skip=1; next }
                    skip && index($0, "rvifm-frecency.lua") { skip=0; next }
                    { skip=0; print }
                ' "$NVIM_INIT" > "$tmp" && mv -f "$tmp" "$NVIM_INIT"
                echo "install: 已从 $NVIM_INIT 移除 rvifm Neovim 注册"
            fi
        else
            echo "install: $NVIM_INIT 无 rvifm 注册可移除"
        fi
    else
        echo "install: 未找到 $NVIM_INIT，跳过"
    fi
    if [ "$UNINSTALL" = 1 ] && [ -e "$NVIM_LUA" ]; then
        if [ "$DRY" = 1 ]; then
            echo "install: [dry-run] 将删除 $NVIM_LUA"
        else
            rm -f "$NVIM_LUA"
            echo "install: 已删除 $NVIM_LUA"
        fi
    fi
}

# 选择 shell：显式参数优先；否则自动检测已安装的 bash/fish/zsh。
SELECTED_SHELLS=()
NOT_DETECTED=()
if [ ${#EXPLICIT_SHELLS[@]} -gt 0 ]; then
    for sh in "${EXPLICIT_SHELLS[@]}"; do
        if printf '%s\n' "${SELECTED_SHELLS[@]:-}" | grep -qx "$sh"; then continue; fi
        SELECTED_SHELLS+=("$sh")
    done
else
    for sh in bash fish zsh; do
        if [ "$sh" = bash ] || command -v "$sh" >/dev/null 2>&1; then
            SELECTED_SHELLS+=("$sh")
        else
            NOT_DETECTED+=("$sh")
        fi
    done
fi

if [ "$UNREGISTER" = 1 ] || [ "$UNINSTALL" = 1 ]; then
    for sh in "${SELECTED_SHELLS[@]}"; do unregister_shell "$sh"; done
    unregister_nvim
    exit 0
fi

for sh in "${SELECTED_SHELLS[@]}"; do register_shell "$sh"; done
for sh in "${NOT_DETECTED[@]}"; do
    echo "install: 未检测到 $sh（command -v $sh 不存在），跳过"
done
register_nvim
