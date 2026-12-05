<!-- rvifm Release 摘要模板（SPEC REL-8）。
     用法：发版 x.y.z 时复制为 docs/release-notes/vx.y.z.md，替换全部 <占位>，
     删除本注释与用不到的小节。
     面向使用者：不写内部批次号 / 任务号 / 提交号，不按提交逐条罗列；
     同一主题的小改动合并成一条。逐条变更链接到 CHANGELOG，不抄进摘要。 -->

> **<一句话主题>**
>
> <这一版解决什么问题、给谁带来什么变化。2–3 句，用使用者看得懂的话。>

## 亮点

- **<主题>**：<使用者能感知的变化，一句话；写明入口（按键 / `:命令` / 配置项）>
- **<主题>**：<同上>
- **<主题>**：<同上>

<!-- 3–6 条，按对使用者的影响从大到小排序。 -->

## 升级须知

- <破坏性变更、配置迁移、默认值变化。没有就写：无，覆盖升级即可。>

## 安装

- **GitHub Release 归档**（本页 Assets）：Linux x64 / aarch64（musl 静态）、Windows x64；校验值见 `SHA256SUMS.txt`。
- **crates.io**：<本版已发布到 crates.io 时写 `cargo install rvifm`；未发布就删除本行。>

## 详细变更

- [CHANGELOG 本版段落](https://github.com/wideweide/rvifm/blob/<tag>/CHANGELOG.md)
- [与上一版的完整提交对比](https://github.com/wideweide/rvifm/compare/<上一版 tag>...<tag>)
