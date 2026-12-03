#!/usr/bin/env python3
"""审计指标：向导条目数、命令覆盖率、测试计数（单一事实源）。

用法：
  python3 scripts/doc_metrics.py          # 人类可读
  python3 scripts/doc_metrics.py --json   # 机器可读（harness_check R16 使用）
"""
import argparse
import glob
import json
import re
from pathlib import Path

root = Path(__file__).resolve().parent.parent

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args()

    tutor_files = sorted(glob.glob(str(root / "assets" / "tutor" / "*.toml")))
    tutor_text = "\n".join(Path(f).read_text(encoding="utf-8") for f in tutor_files)
    tutor_items = len(re.findall(r"^\[\[items\]\]", tutor_text, re.M))

    exec_src = (root / "src" / "app" / "exec.rs").read_text(encoding="utf-8")
    commands = sorted(set(re.findall(r'Some\("([a-z][a-z0-9_-]*)"\)', exec_src)))
    covered = [c for c in commands if re.search(r":" + re.escape(c) + r"\b", tutor_text)]
    missing = [c for c in commands if c not in covered]
    pct = round(len(covered) * 100.0 / len(commands), 1) if commands else 0.0

    tests_src = sum(
        p.read_text(encoding="utf-8", errors="replace").count("#[test]")
        for p in (root / "src").rglob("*.rs")
    )
    tests_integration = sum(
        p.read_text(encoding="utf-8", errors="replace").count("#[test]")
        for p in (root / "tests").rglob("*.rs")
    )

    data = {
        "tutor_modules": len(tutor_files),
        "tutor_items": tutor_items,
        "commands_total": len(commands),
        "commands_covered": len(covered),
        "coverage_pct": pct,
        "missing_commands": missing,
        "tests_src": tests_src,
        "tests_integration": tests_integration,
    }
    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2))
    else:
        print(f"tutor: {data['tutor_modules']} 模块 / {tutor_items} 项")
        print(f"commands: {len(covered)}/{len(commands)} 覆盖（{pct}%），缺: {', '.join(missing) or '无'}")
        print(f"tests: {tests_src} 单元 + {tests_integration} 集成")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
