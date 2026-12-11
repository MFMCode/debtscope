#!/usr/bin/env python3
"""Comprueba que cada nombre de prueba citado en un informe de verificación existe.

Uso: python3 scripts/check-verify-report.py openspec/changes/fase-4/verify-report.md

Busca los identificadores entre comillas inversas que empiezan por `req_`, `rnf_` o `live_`
y exige que exista una `fn` con ese nombre en `crates/`. Sale con 1 si falta alguno.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path


def defined_functions(root: Path) -> set[str]:
    names: set[str] = set()
    pattern = re.compile(r"\bfn\s+([A-Za-z0-9_]+)")
    for path in root.joinpath("crates").rglob("*.rs"):
        names.update(pattern.findall(path.read_text(encoding="utf-8", errors="replace")))
    return names


def cited_tests(report: Path) -> list[str]:
    text = report.read_text(encoding="utf-8")
    found = re.findall(r"`((?:req|rnf|live)_[A-Za-z0-9_]+)`", text)
    return sorted(set(found))


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    root = Path(__file__).resolve().parent.parent
    cited = cited_tests(Path(sys.argv[1]))
    defined = defined_functions(root)
    missing = [name for name in cited if name not in defined]
    print(f"{len(cited)} pruebas citadas, {len(missing)} sin definir")
    for name in missing:
        print(f"  falta: {name}")
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
