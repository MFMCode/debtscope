#!/usr/bin/env python3
"""Tamaño del binario y tiempo de compilación de cada gramática (T-20).

Compila el CLI en modo *release* desde cero (un directorio de destino nuevo por
caso, con todos los núcleos y con `-j1`) sin gramáticas, con cada una sola y con
todas. Imprime una tabla Markdown
y, si existe `GITHUB_STEP_SUMMARY`, la añade también al resumen del trabajo.

    python3 scripts/grammar-sizes.py [--only rust,python]
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

GRAMMARS = ["rust", "python", "typescript", "javascript", "java", "kotlin", "swift"]
ROOT = Path(__file__).resolve().parent.parent
EXE = "debtscope.exe" if os.name == "nt" else "debtscope"


def build(features: str, jobs: int | None) -> dict:
    target = Path(tempfile.mkdtemp(prefix="debtscope-sizes-"))
    command = [
        "cargo", "build", "--release", "-p", "debtscope-cli",
        "--no-default-features", "--features", features,
        "--target-dir", str(target),
    ]
    if jobs:
        command += ["--jobs", str(jobs)]
    started = time.monotonic()
    try:
        build = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
        if build.returncode != 0:
            sys.exit(f"cargo falló con las features '{features}':\n{build.stderr[-4000:]}")
        elapsed = time.monotonic() - started
        size = (target / "release" / EXE).stat().st_size
    finally:
        shutil.rmtree(target, ignore_errors=True)
    return {"seconds": elapsed, "bytes": size}


def table(results: dict) -> str:
    base = results["none"]
    lines = [
        f"### {sys.platform} (`cargo build --release`, desde cero, {os.cpu_count()} CPU)",
        "",
        "Con `-j1` el tiempo es el trabajo total de compilación: no lo enmascara el paralelismo, "
        "y su diferencia con `none` es el coste de la gramática.",
        "",
        "| Gramáticas | Binario (MiB) | Aporta (MiB) | Compilación (s) | Con `-j1` (s) | Aporta con `-j1` (s) |",
        "|---|---:|---:|---:|---:|---:|",
    ]
    for name, r in results.items():
        lines.append(
            f"| {name} | {r['bytes'] / 2**20:.2f} | {(r['bytes'] - base['bytes']) / 2**20:+.2f} "
            f"| {r['seconds']:.0f} | {r['serial']:.0f} | {r['serial'] - base['serial']:+.0f} |"
        )
    return "\n".join(lines) + "\n"


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--only", help="lista de gramáticas separadas por comas")
    args = parser.parse_args()
    chosen = args.only.split(",") if args.only else GRAMMARS

    cases = {"none": ""}
    cases.update({name: name for name in chosen})
    cases["all"] = ",".join(GRAMMARS)

    # Una compilación previa, descartada, calienta la caché del disco y del registro.
    print("== calentamiento", file=sys.stderr, flush=True)
    build("", None)
    results = {}
    for name, features in cases.items():
        print(f"== {name}", file=sys.stderr, flush=True)
        results[name] = build(features, None)
        results[name]["serial"] = build(features, 1)["seconds"]

    text = table(results)
    print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a", encoding="utf-8") as out:
            out.write(text + "\n")


if __name__ == "__main__":
    main()
