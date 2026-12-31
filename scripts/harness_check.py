#!/usr/bin/env python3
"""M35-2：harness 一致性检查（十六条规则；R14/R15 为契约落地口径审计增补，R16 为文档数字自愈）。

CI（required check）与本地 pre-commit 共用。退出码非 0 = 存在漂移。
用法：python3 scripts/harness_check.py [repo_root]
"""
import re
import subprocess
import sys
from pathlib import Path

root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).parent.parent

def read(*parts):
    return (root.joinpath(*parts)).read_text(encoding="utf-8", errors="replace")

problems = []

def check(rule, ok, detail):
    if not ok:
        problems.append(f"[{rule}] {detail}")

# ── 读文档 ─────────────────────────────────────────────────────────────
tasks = read("docs", "TASKS.md")
state = read("docs", "STATE.md")
agents = read("AGENTS.md")
plan = read("docs", "PLAN.md")
readme = read("README.md")
spec = read("docs", "SPEC.md")

# 批次段抽取：## Mxx — 标题（含 ✅/执行中）
batch_heads = re.findall(
    r"^## ((?:M\d+|FIX-[\d-]+|REL-\d+)) — [^\n]*?(✅ 已完成[^\n]*|执行中[^\n]*|待确认[^\n]*)?$",
    tasks,
    re.M,
)
# 每批次内未勾选任务数
def unchecked_in_batch(batch_head_line):
    idx = tasks.find(batch_head_line)
    nxt = tasks.find("\n## ", idx + 1)
    body = tasks[idx:nxt if nxt >= 0 else len(tasks)]
    return len(re.findall(r"^- \[ \\]", body, re.M))

# ── 规则 1：STATE 不得在某批次全部勾选后仍写"执行中" ─────────────────
for head, status in batch_heads:
    mid = head  # findall 的组已是批次号（无 ## 前缀）
    if "执行中" in status or "▶" in status:
        # 批次标题写执行中——规则 3 一并覆盖（TASKS 自身）
        n = unchecked_in_batch(head)
        check("R1/R3-TASKS", n > 0,
              f"TASKS 批次 {mid} 标记执行中但未勾任务 {n} 个（应为已完成或真有未勾）")
    # 同分句限定（[^;。\n]）——避免"M0–M34 完成；M35 执行中"这类列举行误报。
    state_m = re.search(
        r"当前阶段[^;；。\n]*" + re.escape(mid)
        + r"[^;；。\n]*执行中", state)
    if state_m:
        n = unchecked_in_batch(head)
        check("R1-STATE", n > 0,
              f"STATE 写 {mid} 执行中，但 TASKS 中该批次未勾任务 {n} 个")

# ── 规则 2：AGENTS §10 当前阶段/任务/基线与 STATE 一致 ────────────────
state_ver = re.search(r"(\d+\.\d+\.\d+)[^\n]{0,40}已发布", state)
agents_ver = re.search(r"(\d+\.\d+\.\d+)[^\n]{0,40}已发布", agents)
if state_ver and agents_ver:
    check("R2-AGENTS", state_ver.group(1) == agents_ver.group(1),
          f"AGENTS 基线版本 {agents_ver.group(1)} ≠ STATE {state_ver.group(1)}")
if "AUDIT-1" in agents and "AUDIT 18/18" in state:
    check("R2-AGENTS", False, "AGENTS §10 仍指向 AUDIT-1（STATE 显示 AUDIT 已完成）")

# ── 规则 3：TASKS 批次标题与勾选状态一致（已并入规则 1 循环） ─────────

# ── 规则 4：PLAN 版本小节标题与正文一致 ──────────────────────────────
for m in re.finditer(r"^### (\d+\.\d+\.\d+)(（[^）]*）)\n", plan, re.M):
    ver, paren = m.group(1), m.group(2)
    body = plan[m.end():m.end() + 800]
    head_ok = ("已发布" in paren) == bool(
        re.search(r"GitHub Release 已发布|已发布并验证", body))
    skipped = "跳过" in body
    if not head_ok and not skipped:
        check("R4-PLAN", False,
              f"PLAN 版本 {ver} 小节标题（{paren.strip('（）')}）与正文发布结论不一致")

# ── 规则 5：SPEC SIMPLIFIED/OUT_OF_SCOPE 与 README 能力表不冲突 ────────
# 人工白名单：SPEC 明确写"已升级/已交付"的例外不算冲突。
whitelist = [
    (".7z", "M26-3"),
    ("虚拟浏览已由 M26-3", "M26-3"),
]
for m in re.finditer(r"^(- `\.[a-z0-9]+` /? ?(?:`\.[a-z0-9]+` )?(?:不提供|不支持)虚拟浏览[^\n]*)$", spec, re.M):
    line = m.group(1)
    if any(w[0] in line and w[1] in line for w in whitelist):
        continue
    check("R5-SPEC", False, f"SPEC 仍写不支持虚拟浏览（与 README 能力表冲突）: {line[:80]}")

# ── 规则 6：文档测试数字 = src/ 内 #[test] 总数 ─────────────────────
n_tests = sum(
    rs.read_text(encoding="utf-8", errors="replace").count("#[test]")
    for rs in (root / "src").rglob("*.rs")
)
# 只校验 STATE 的"当前阶段/阶段状态"两行——批次关闭记录中的数字为
# 关闭时点快照（非当前值），不在校验范围。
if n_tests:
    for line in state.splitlines():
        if line.startswith("- **当前阶段**") or line.startswith("- **阶段状态**"):
            for m in re.finditer(r"(\d+) 单测", line):
                if int(m.group(1)) != n_tests:
                    check("R6-COUNT", False,
                          f"STATE 状态行写 {m.group(1)} 单测，实际 {n_tests}"
                          f"（口径：src/ 内 #[test] 计数）: {line[:60]}")

# ── 规则 7：README 版本状态与 STATE 发布状态一致 ──────────────────────
rm_publishing = "发布中" in readme[:600]
st_published = bool(re.search(r"已发布.*GitHub Release|GitHub Release 已发布", state[:1500]))
if rm_publishing and st_published:
    check("R7-README", False, "README 写'发布中'而 STATE 已记录发布完成")

# ── 规则 8：向导模块 ↔ ACCEPTANCE 映射表完整（M56-10） ───────────────
notes = read("docs", "NOTES.md")
acceptance = read("docs", "ACCEPTANCE.md")
s = notes.find("<!-- TUTOR-ACCEPTANCE-MAP:START -->")
e = notes.find("<!-- TUTOR-ACCEPTANCE-MAP:END -->")
map_text = notes[s:e] if s >= 0 and e > s else ""
module_ids = [p.stem for p in (root / "assets" / "tutor").glob("*.toml")]
mapped = set(re.findall(r"^\|\s*([a-z_]+)\s*\|", map_text, re.M))
missing_modules = [m for m in module_ids if m not in mapped]
check("R8-TUTOR-MAP", bool(map_text) and not missing_modules,
      f"NOTES 向导映射表缺失模块: {missing_modules}" if missing_modules
      else "NOTES 缺少 TUTOR-ACCEPTANCE-MAP 标记块")
sections = set(re.findall(r"^## (\d+)\.", acceptance, re.M))
bad_refs = [ref for ref in re.findall(r"§(\d+)", map_text) if ref not in sections]
check("R8-TUTOR-MAP", not bad_refs,
      f"向导映射表引用了不存在的 ACCEPTANCE 章节: {bad_refs}")

# ── 规则 9：README/GUIDE/help 无过期 tutor 数字与 vifm 预览错误表述 ──
readme_text = readme
guide_text = read("docs", "GUIDE.md")
help_text = read("src", "app", "help.txt")
stale_docs = [
    name
    for name, text in (
        ("README.md", readme_text),
        ("docs/GUIDE.md", guide_text),
        ("src/app/help.txt", help_text),
    )
    if "13 模块 100 项" in text or "13个模块100项" in text
]
check("R9-DOCS", not stale_docs, f"过期 tutor 条目数（13 模块 100 项已过期，应为 doc_metrics.py 当前值）: {stale_docs}")
check("R9-README", "无内建能力" not in readme_text,
      "README 仍称 vifm 文档预览『无内建能力』（实际 :view 内建文本/目录预览）")

# ── R10：PLAN 批次行状态与 TASKS 未勾数一致 ───────────────────────────
plan_rows = []
for line in plan.splitlines():
    if not line.startswith("| M") and not line.startswith("| FIX-") and not line.startswith("| REL-"):
        continue
    cols = [c.strip() for c in line.strip().strip("|").split("|")]
    if len(cols) >= 4:
        plan_rows.append((cols[0], cols[-2]))
for mid, status in plan_rows:
    if "待确认" not in status and "执行中" not in status:
        continue
    block = re.search(
        r"^## " + re.escape(mid) + r" — .*?(?=^## |\Z)", tasks, re.M | re.S
    )
    if block and not re.search(r"^- \[ \]", block.group(0), re.M):
        check("R10-PLAN", False, f"PLAN 写 {mid} {status}，但 TASKS 无未勾任务")

# ── R11：发布事实（静态可核部分）─────────────────────────────────────
changelog = read("CHANGELOG.md")
manifest = (root / "Cargo.toml").read_text(encoding="utf-8", errors="replace")
cargo_ver = re.search(r'^version = "([^"]+)"', manifest, re.M)
if cargo_ver:
    ver = cargo_ver.group(1)
    if not re.search(r"^## \[" + re.escape(ver) + r"\]", changelog, re.M):
        check("R11-RELEASE", False, f"Cargo 版本 {ver} 在 CHANGELOG 无对应发布段")
    guide_text = read("docs", "GUIDE.md")
    if ver != "1.0.0" and "cargo install rvifm" in readme and not (
        "版本滞后" in (readme + guide_text)
        or f"已对齐 {ver}" in (readme + guide_text)
        or f"均为 {ver}" in (readme + guide_text)
    ):
        check("R11-RELEASE", False, "cargo install 引导存在但 README/GUIDE 未标注版本状态")

# ── R12：CI 结论（CI 注入 RVIFM_MAIN_CI 时生效；本地缺省跳过）──────────
ci_status = __import__("os").environ.get("RVIFM_MAIN_CI")
if ci_status == "failure" and "全绿" in (readme + state):
    check("R12-CI", False, "main CI 为 failure，但 README/STATE 仍写「全绿」")

# ── R13：STATE 阶段上界 = TASKS 最大批次号（M101-3）─────────────────
all_batches = re.findall(r"^## (M\d+) — ", tasks, re.M)
max_batch = max((int(b[1:]) for b in all_batches), default=0)
stage_line = next((l for l in state.splitlines() if l.startswith("- **当前阶段**")), "")
range_m = re.search(r"M\d+\s*[–-]\s*M(\d+)", stage_line)
first_m = re.search(r"M(\d+)", stage_line)
stage_max = int(range_m.group(1)) if range_m else (int(first_m.group(1)) if first_m else 0)
check("R13-STAGE", stage_max == max_batch,
      f"STATE 当前阶段上界 M{stage_max} ≠ TASKS 最大批次 M{max_batch}")

# ── R14：ACCEPTANCE 未勾项必须带 deferred/人工验收标记 ──────────────
# 历史批次的未勾项要么已勾选，要么明确标注延期原因；裸 `- [ ]` 会造成
# “TASKS 已全勾但验收仍悬空”的审计盲区（见 REVIEW「契约落地全面审计」）。
_unchecked_markers = ("deferred", "人工验收", "SIMPLIFIED", "留后续", "待确认", "待验")
_body_start = acceptance.find("## 2. M0")
_acc_body = acceptance[_body_start:] if _body_start >= 0 else acceptance
_unmarked = [
    line for line in _acc_body.splitlines()
    if line.startswith("- [ ]") and not any(m in line for m in _unchecked_markers)
]
check("R14-ACC-DEFERRED", not _unmarked,
      f"ACCEPTANCE 有 {len(_unmarked)} 个未勾项缺少 deferred/人工验收标记，"
      f"首例: {_unmarked[0][:80]}" if _unmarked else "")

# FIX-14：章节号唯一性——FIX-13 曾误用 §146 与 REVIEW-TPL 重号，导致 §146 引用歧义。
_acc_nums = re.findall(r"^## (\d+)\.", acceptance, re.M)
_dup_nums = sorted({n for n in _acc_nums if _acc_nums.count(n) > 1}, key=int)
check("R14-ACC-NUM", not _dup_nums,
      f"ACCEPTANCE 章节号重复: {_dup_nums}" if _dup_nums else "")

# ── R15：契约简化项 / 各契约文档在 ACCEPTANCE 有对应条目 ──────────
# 契约超前于实现时必须有可见的验收缺口，避免“契约写了=已实现”的误读。
# 同时要求 docs/ 下每份 *-CONTRACT.md 至少在 ACCEPTANCE 被引用一次（AUDIT-FU-5）。
_required_contract_tokens = ("V5-2", "V5-3")
_missing_tokens = [t for t in _required_contract_tokens if t not in acceptance]
_contract_names = sorted(
    p.name[:-3] for p in (root / "docs").glob("*-CONTRACT.md")
)
_missing_contracts = [n for n in _contract_names if n not in acceptance]
check("R15-CONTRACT-COVERAGE", not _missing_tokens and not _missing_contracts,
      f"ACCEPTANCE 缺少契约简化项 {_missing_tokens} 或契约文档引用 {_missing_contracts}"
      if (_missing_tokens or _missing_contracts) else "")

# ── R16：向导条目数/命令覆盖率与 README/GUIDE/COMPARISON 一致 ────────
try:
    import json as _json
    import subprocess as _sp
    metrics = _json.loads(_sp.check_output(
        [sys.executable, str(root / "scripts" / "doc_metrics.py"), "--json"],
        text=True,
    ))
    for _doc, _text, _skip_tables in (
        ("README.md", readme, True),
        ("docs/GUIDE.md", read("docs", "GUIDE.md"), True),
        ("docs/COMPARISON.md", read("docs", "COMPARISON.md"), False),
    ):
        # README/GUIDE 只看"当前状态/当前说明"行，跳过历史里程碑表；COMPARISON 功能盘点表是当前状态，须扫描。
        _current = "\n".join(
            _line for _line in _text.splitlines()
            if (not _skip_tables or not _line.lstrip().startswith("|"))
            and "已完成" not in _line
        )
        for _m in re.finditer(r"14\s*(?:个)?模块\s*(\d+)\s*项", _current):
            check("R16-TUTOR-COUNT", int(_m.group(1)) == metrics["tutor_items"],
                  f"{_doc} 写 {_m.group(1)} 项，实际 {metrics['tutor_items']}")
        for _m in re.finditer(r"(\d+)\s*/\s*(\d+)\s*条命令", _current):
            got = (int(_m.group(1)), int(_m.group(2)))
            want = (metrics["commands_covered"], metrics["commands_total"])
            check("R16-TUTOR-COVER", got == want,
                  f"{_doc} 写 {got[0]}/{got[1]}，实际 {want[0]}/{want[1]}")
        if "覆盖 100%" in _current and metrics["coverage_pct"] < 100:
            check("R16-TUTOR-PCT", False,
                  f"{_doc} 仍写覆盖 100%，实际 {metrics['coverage_pct']}%")

    # I18N-AUDIT：完整 Git 历史下校验英文档基线 hash 存在且是 HEAD 祖先；浅克隆/非仓库跳过。
    def _baseline_ok(h: str) -> bool:
        try:
            repo = subprocess.run(
                ["git", "-C", str(root), "rev-parse", "--git-dir"],
                capture_output=True, text=True,
            )
            if repo.returncode != 0:
                return True
            shallow = subprocess.run(
                ["git", "-C", str(root), "rev-parse", "--is-shallow-repository"],
                capture_output=True, text=True,
            )
            if shallow.returncode == 0 and shallow.stdout.strip() == "true":
                return True
            exists = subprocess.run(
                ["git", "-C", str(root), "cat-file", "-e", f"{h}^{{commit}}"],
                capture_output=True,
            )
            if exists.returncode != 0:
                return False
            ancestor = subprocess.run(
                ["git", "-C", str(root), "merge-base", "--is-ancestor", h, "HEAD"],
                capture_output=True,
            )
            return ancestor.returncode == 0
        except OSError:
            return True

    # I18N-2 / I18N-EXPAND-1：全部 *.en.md 头部基线 + 版本号；英文档不进指标扫描。
    for _en_path in sorted(root.glob("*.en.md")) + sorted((root / "docs").glob("*.en.md")):
        _en = str(_en_path.relative_to(root))
        _en_text = read(_en)
        _en_head = "\n".join(_en_text.splitlines()[:6])
        _bm = re.search(r"Translated from .+ @ ([0-9a-f]+), version ([0-9.]+)", _en_head)
        check("R16-EN-BASELINE", bool(_bm), f"{_en} 缺 Translated from @ <hash>, version <x.y.z> 基线注释" if not _bm else "")
        if _bm:
            check("R16-EN-VER", _bm.group(2) == metrics["version"],
                  f"{_en} 版本 {_bm.group(2)} ≠ Cargo.toml {metrics['version']}")
            check("R16-EN-HASH", _baseline_ok(_bm.group(1)),
                  f"{_en} 基线 hash {_bm.group(1)} 不存在或不是 HEAD 祖先")
        if _en in ("README.en.md", "docs/GUIDE.en.md"):
            check("R16-EN-STALE", not re.search(r"127\s+items|100%\s+coverage|14\s+modules\s+127", _en_text),
                  f"{_en} 仍含过期统计（127 项 / 100% 覆盖）")
    check("R16-EN-LINK", "README.en.md" in readme,
          "中文 README 缺 README.en.md 英文入口")
    # I18N-AUDIT：内嵌 help.txt 向导计数与 doc_metrics 同源。
    for _m in re.finditer(r"14\s*(?:个)?模块\s*(\d+)\s*项", read("src", "app", "help.txt")):
        check("R16-HELP-TUTOR-COUNT", int(_m.group(1)) == metrics["tutor_items"],
              f"src/app/help.txt 写 {_m.group(1)} 项，实际 {metrics['tutor_items']}")

    # DOC-METRICS-EXT：STATE 状态行测试计数与 doc_metrics.py 一致（单一事实源）。
    for _line in state.splitlines():
        if _line.startswith("- **当前阶段**") or _line.startswith("- **阶段状态**"):
            for _m in re.finditer(r"(\d+) 单测", _line):
                if int(_m.group(1)) != metrics["tests_src"]:
                    check("R16-STATE-COUNT", False,
                          f"STATE 状态行写 {_m.group(1)} 单测，"
                          f"doc_metrics 实测 {metrics['tests_src']}: {_line[:60]}")
except Exception as _e:
    check("R16-TUTOR", False, f"doc_metrics 执行失败: {_e}")

# ── 结果 ─────────────────────────────────────────────────────────────
if problems:
    print(f"harness_check: {len(problems)} 项不一致")
    for p in problems:
        print("  " + p)
    sys.exit(1)
print("harness_check: OK（十六条规则全部通过）")
