# integrate/ — 用 rvifm 内置 frecency 取代独立 frecency 项目

独立项目 `frecency`（Bash + SQLite + fzf）提供的 shell 与 Neovim 集成已改写为
调用 rvifm 内置 frecency 模块（redb 存储、Rust CLI，砍掉 sqlite3 / fzf / gawk /
flock 依赖链）。行为契约见 [docs/FRECENCY-CONTRACT.md](../docs/FRECENCY-CONTRACT.md)。

## 安装

```bash
bash install.sh              # 自动检测 bash/fish/zsh + Neovim 并注册（幂等）
bash install.sh --dry-run    # 只预览将要写什么，不改文件
bash install.sh fish         # 仅注册指定 shell（可给多个）
bash install.sh --unregister # 移除已写入的 marked 注册块
bash install.sh --uninstall  # 移除注册块 + 删除安装的 nvim Lua 副本
```

- **shell**：自动检测 `bash` / `fish` / `zsh`（fish/zsh 需 `command -v` 可见），
  向对应 rc 追加带标记的幂等行（bash/zsh：`eval "$(rvifm init <shell>)"`；
  fish：`rvifm init fish | source`）；每个 shell 都会输出明确状态（已注册 /
  已存在 / 未检测到跳过 / 旧 frecency 冲突跳过）。
- **Neovim**：若 `~/.config/nvim/init.lua` 存在，复制 `nvim-rvifm-frecency.lua`
  到 `~/.config/nvim/rvifm-frecency.lua` 并自动追加 marked
  `dofile("<安装后路径>")`；已有标记/已引用则跳过；检测到旧 frecency 集成痕迹
  则报告冲突并跳过。`init.lua` 不存在时不创建它，只安装副本并打印手动提示。
- 旧 `frecency` 项目的文件不会被动；自检 `rvifm --version` 与
  `rvifm list --topic dir`（卸载模式跳过自检）。

## 命令对照（原项目 → rvifm 方案）

| 原命令 | rvifm 方案 | 说明 |
|---|---|---|
| `o [query]` | `rvifm list --topic unified [--query q]`（空参 `--interactive`） | unified 与 TUI `o` 同源全局 aging；交互选目录 cd / 文件输出路径 |
| `j [query]` | `rvifm list --topic dir --query q` 首行 | 空参→`$HOME`；`-` / 已存在目录直通；无匹配 stderr 报错退出 1 |
| `ji [query]` | `rvifm list --topic dir --interactive [--query q]` | 交互选目录并 cd |
| `M <kw>` | `rvifm record --topic dir --keyword <kw> "$PWD"` | keyword 书签 |
| `frecency file add <path>` | `rvifm record --topic file <path>` | Neovim 钩子自动调用（5s 内同路径去重） |
| `frecency recent 5 <path>` | `rvifm recent --topic file --within 5 <path>` | 只读最近访问检查 |
| `J` / `jc` / `je` | **不提供** | 2026-12-17 用户裁决不对齐（命令过多难记）；TUI `:J` 保留 |
| `frecency file remove` | **不实现** | 用 rvifm TUI 内 `d` 键 |
| Alt-T（插入路径） | Ctrl-T（bash/zsh）/ `bind \ct`（fish） | 用 `rvifm list --topic dir --interactive` 插入路径 |

## 已知差异

- **历史不迁移**：旧 SQLite `file.db` 历史废弃，新历史从 0 开始。
- **去重**：Neovim 打开已有文件前用只读 `rvifm recent --topic file --within 5`
  跳过 rvifm 已记录的同一导航（与原项目一致）；`BufNewFile` 直接记录。
- **UI**：fzf 双模 → ratatui 自绘（↑/↓/j/k/Esc/Enter），预览同源；命令替换
  捕获时 UI 走 `/dev/tty`、选中路径写 stdout（`list --interactive`）。
- **依赖**：sqlite3 ≥ 3.35 + exp()、fzf ≥ 0.48、flock、gawk → rvifm 二进制本身。
- **shell remove/undo**：未实现（TUI 内 `d` 键 + `u` 撤销）。
- **shell 辅助命令**：不提供 `J`/`jc`/`je`。

## 文件

- `install.sh`：自动检测/注册 shell 与 Neovim + 冲突/幂等检测 + 自检。
- `nvim-rvifm-frecency.lua`：BufReadPre/BufReadPost/BufNewFile 钩子，保留输入
  路径与 `$PWD` 符号链接形式，异步 `recent` 去重后 `record`。
