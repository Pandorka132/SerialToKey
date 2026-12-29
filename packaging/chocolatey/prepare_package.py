#!/usr/bin/env python3
"""Prepare a versioned Chocolatey package source tree from a release checksum."""

from __future__ import annotations

import argparse
import re
import shutil
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
PACKAGE_DIR = Path(__file__).resolve().parent


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--version", required=True)
    parser.add_argument("--sha256", required=True)
    parser.add_argument("--output-dir", required=True, type=Path)
    args = parser.parse_args()

    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.-]+)?", args.version):
        raise SystemExit("Invalid package version.")
    if not re.fullmatch(r"[0-9a-fA-F]{64}", args.sha256):
        raise SystemExit("Invalid SHA-256 checksum.")

    with (ROOT / "Cargo.toml").open("rb") as cargo_file:
        cargo_version = tomllib.load(cargo_file)["package"]["version"]
    if cargo_version != args.version:
        raise SystemExit(
            f"Release version {args.version} does not match Cargo.toml {cargo_version}."
        )

    output_dir = args.output_dir.resolve()
    tools_dir = output_dir / "tools"
    tools_dir.mkdir(parents=True, exist_ok=True)

    nuspec = (PACKAGE_DIR / "serialtokey.nuspec.in").read_text(encoding="utf-8")
    install = (PACKAGE_DIR / "chocolateyInstall.ps1.in").read_text(encoding="utf-8")
    uninstall = (PACKAGE_DIR / "chocolateyUninstall.ps1").read_text(encoding="utf-8")

    nuspec = nuspec.replace("__VERSION__", args.version)
    install = install.replace("__VERSION__", args.version)
    install = install.replace("__SHA256__", args.sha256.lower())

    (output_dir / "serialtokey.nuspec").write_text(nuspec, encoding="utf-8", newline="\n")
    (tools_dir / "chocolateyInstall.ps1").write_text(install, encoding="utf-8", newline="\n")
    shutil.copyfile(PACKAGE_DIR / "chocolateyUninstall.ps1", tools_dir / "chocolateyUninstall.ps1")


if __name__ == "__main__":
    main()
