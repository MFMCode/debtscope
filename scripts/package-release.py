#!/usr/bin/env python3
"""Empaqueta el binario de una versión para publicarlo en una release de GitHub.

Uso: python3 scripts/package-release.py <tag> <target> <binario> [--out DIR] [--root DIR]

Comprueba que `<tag>` es `v<versión de Cargo.toml>`, crea `debtscope-<tag>-<target>.tar.gz`
(`.zip` si el destino es Windows) con el binario, `README.md` y `LICENSE`, y escribe a su lado
`<archivo>.sha256` en el formato de `shasum -a 256`, que `shasum -c` acepta.

El archivo es reproducible: mismas entradas, mismos bytes. Sale con 1 y un mensaje si algo falla.
"""
from __future__ import annotations

import argparse
import gzip
import hashlib
import io
import re
import sys
import tarfile
import zipfile
from pathlib import Path

NAME = "debtscope"
TARGET = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9_.-]*$")
TAG = re.compile(r"^v\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$")
EXTRAS = ("README.md", "LICENSE")


class PackageError(Exception):
    pass


def workspace_version(root: Path) -> str:
    """La versión de `[workspace.package]` en el `Cargo.toml` de `root`."""
    try:
        text = (root / "Cargo.toml").read_text(encoding="utf-8")
    except OSError as error:
        raise PackageError(f"no se puede leer {root / 'Cargo.toml'}: {error.strerror}")
    section = re.search(r"^\[workspace\.package\]\s*$(.*?)(?=^\[|\Z)", text, re.M | re.S)
    found = re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.M) if section else None
    if not found:
        raise PackageError("Cargo.toml no tiene `version` en [workspace.package]")
    return found.group(1)


def package(tag: str, target: str, binary: Path, out: Path, root: Path) -> Path:
    if not TAG.fullmatch(tag):
        raise PackageError(f"el tag `{tag}` no tiene el formato vX.Y.Z")
    if not TARGET.fullmatch(target):
        raise PackageError(f"el destino `{target}` tiene caracteres no válidos")
    version = workspace_version(root)
    if tag != f"v{version}":
        raise PackageError(f"el tag `{tag}` no coincide con la versión {version} de Cargo.toml")
    if not binary.is_file():
        raise PackageError(f"no existe el binario {binary}")
    members = [(binary, NAME + (".exe" if "windows" in target else ""), True)]
    for extra in EXTRAS:
        if not (root / extra).is_file():
            raise PackageError(f"falta {extra} en {root}")
        members.append((root / extra, extra, False))

    folder = f"{NAME}-{tag}-{target}"
    windows = "windows" in target
    archive = out / (folder + (".zip" if windows else ".tar.gz"))
    out.mkdir(parents=True, exist_ok=True)
    if windows:
        write_zip(archive, folder, members)
    else:
        write_tar_gz(archive, folder, members)
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    (out / (archive.name + ".sha256")).write_text(f"{digest}  {archive.name}\n", encoding="utf-8")
    return archive


def write_tar_gz(archive: Path, folder: str, members: list[tuple[Path, str, bool]]) -> None:
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for source, name, executable in members:
            data = source.read_bytes()
            info = tarfile.TarInfo(f"{folder}/{name}")
            info.size = len(data)
            info.mode = 0o755 if executable else 0o644
            info.mtime = 0
            info.uid = info.gid = 0
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    # `mtime=0` y sin nombre de archivo en la cabecera de gzip para que sea reproducible.
    with open(archive, "wb") as handle:
        with gzip.GzipFile(filename="", mode="wb", fileobj=handle, mtime=0) as gz:
            gz.write(raw.getvalue())


def write_zip(archive: Path, folder: str, members: list[tuple[Path, str, bool]]) -> None:
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zf:
        for source, name, _ in members:
            info = zipfile.ZipInfo(f"{folder}/{name}", date_time=(1980, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            zf.writestr(info, source.read_bytes())


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("tag")
    parser.add_argument("target")
    parser.add_argument("binary", type=Path)
    parser.add_argument("--out", type=Path, default=Path("dist"))
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parent.parent)
    args = parser.parse_args(argv)
    try:
        archive = package(args.tag, args.target, args.binary, args.out, args.root)
    except PackageError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    print(archive)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
