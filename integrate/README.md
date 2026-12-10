# integrate/ — 用 rvifm 内置 frecency 取代独立 frecency 项目

独立项目 `frecency`（Bash + SQLite + fzf）提供的 shell 命令与 Neovim 集成，
已全部改写为调用 rvifm 内置 frecency 模块（redb 存储、Rust CLI，砍掉
sqlite3 / fzf / gawk / flock 依赖链）。行为契约见
[docs/FRECENCY-CONTRACT.md](../docs/FRECENCY-CONTRACT.md)。

## 安装

```bash
# 1. shell 集成（bash/zsh/fish 三选一）
bash install.sh            # 注册 eval "$(rvifm init bash)" 到 ~/.bashrc
bash install.sh --dry-run  # 只预览写哪里

# 2. Neovim 集成：手动在 init.lua 加入（不自动写入）
#    dofile("<本目录>/nvim-rvifm-frecency.lua")
```

## 命令对照（原项目 → rvifm 方案）

| 原命令 | rvifm 方案 | 说明 |
|---|---|---|
| `o [query]` | `rvifm list --topic unified [--query q]` | unified = dir + file 简单合并 |
| `j [query]` | `rvifm list --topic dir --query q` | 空参 → `cd $HOME` |
| `ji [query]` | `rvifm list --topic dir [--query q]` | TTY 自动进交互 UI |
| `J [query]` | `rvifm list --topic file [--query q]` | 输出文件路径 |
| `jc [query]` | `J` 选中后 `wl-copy -p`（缺省 `xclip -selection clipboard`） | 不换行 |
| `je [query]` | `J` 选中后 `${EDITOR:-vi} -- <path>` | |
| `M <kw>` | `rvifm record --topic dir --keyword <kw> "$PWD"` | keyword 书签 |
| `frecency file add <path>` | `rvifm record --topic file <path>` | Neovim 钩子自动调用 |
| `frecency file remove` | **不实现** | 用 rvifm TUI 内 `d` 键 |
| Alt-T（插入路径） | Ctrl-T（bash/zsh）/ `bind \ct`（fish） | cd 后记录 + pick |

## 已知差异

- **历史不迁移**：旧 SQLite `file.db` 历史废弃，新历史从 0 开始。
- **无去重**：rvifm 与 Neovim 各自写各自 DB（原项目 vifm 5 秒去重不再需要）。
- **UI**：fzf 双模 → ratatui 自绘（↑/↓/j/k/Esc/Enter），预览同源。
- **依赖**：sqlite3 ≥ 3.35 + exp()、fzf ≥ 0.48、flock、gawk → rvifm 二进制本身。
- **shell remove/undo**：未实现（TUI 内 `d` 键 + `u` 撤销）。

## 文件

- `install.sh`：注册 eval + 自检（`rvifm --version` / `rvifm list`）。
- `nvim-rvifm-frecency.lua`：BufReadPost / BufNewFile 钩子，异步 record。
