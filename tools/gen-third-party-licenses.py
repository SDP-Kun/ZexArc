#!/usr/bin/env python3
"""Generate THIRD-PARTY-LICENSES.txt from Cargo.lock and the cargo registry.

The installer must ship the license texts of every linked crate.  This script
walks each registry package in Cargo.lock, collects its ``LICENSE*`` files (plus
the LICENCE / COPYING / COPYRIGHT / NOTICE spellings some crates use), and
writes one copy of each distinct text with the crates that use it.  Run it from
the repository root after changing dependencies::

    python tools/gen-third-party-licenses.py

Crates without any license file are listed explicitly with the license
expression declared in their package metadata, so the gap is visible in review
instead of silently disappearing.
"""

from __future__ import annotations

import hashlib
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CARGO_LOCK = REPO_ROOT / "Cargo.lock"
OUTPUT = REPO_ROOT / "THIRD-PARTY-LICENSES.txt"


@dataclass
class Package:
    name: str
    version: str
    source: str | None


@dataclass
class LicenseText:
    digest: str
    text: str
    crates: list[tuple[str, str, str]] = field(default_factory=list)


def parse_lock(path: Path) -> list[Package]:
    # Cargo.lock is TOML, but pulling in a TOML parser just for two keys is not
    # worth it.  [[package]] blocks are line-oriented and stable.
    packages: list[Package] = []
    name: str | None = None
    version: str | None = None
    source: str | None = None
    in_package = False

    def flush() -> None:
        nonlocal name, version, source
        if name and version:
            packages.append(Package(name, version, source))
        name = version = source = None

    for raw_line in path.read_text(encoding="utf-8").splitlines():
        line = raw_line.strip()
        if line == "[[package]]":
            flush()
            in_package = True
        elif line.startswith("[") and line != "[[package]]":
            if in_package:
                flush()
            in_package = False
        elif in_package:
            match = re.match(r'^(name|version|source)\s*=\s*"([^"]*)"$', line)
            if match:
                key, value = match.groups()
                if key == "name":
                    name = value
                elif key == "version":
                    version = value
                else:
                    source = value
    flush()
    return packages


def registry_package_dir(package: Package, registry_roots: list[Path]) -> Path | None:
    # Registry sources look like "registry+https://github.com/rust-lang/crates.io-index".
    if not package.source or not package.source.startswith("registry+"):
        return None
    dir_name = f"{package.name}-{package.version}"
    for root in registry_roots:
        candidate = root / dir_name
        if candidate.is_dir():
            return candidate
    return None


LICENSE_PREFIXES = ("LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE")


def license_files(package_dir: Path) -> list[Path]:
    # Match LICENSE* (LICENSE, LICENSE-MIT, LICENSE-APACHE, LICENSE.txt, ...)
    # plus the common LICENCE / COPYING / COPYRIGHT / NOTICE spellings.
    return sorted(
        path
        for path in package_dir.iterdir()
        if path.is_file()
        and path.name.upper().startswith(LICENSE_PREFIXES)
    )


def normalize(text: str) -> str:
    return text.replace("\r\n", "\n").replace("\r", "\n").strip() + "\n"


def declared_license(package_dir: Path) -> str | None:
    """Read the `license` field from the package's normalized Cargo.toml."""
    manifest = package_dir / "Cargo.toml"
    if not manifest.is_file():
        return None
    for line in manifest.read_text(encoding="utf-8", errors="replace").splitlines():
        match = re.match(r'^license\s*=\s*"([^"]*)"\s*$', line.strip())
        if match:
            return match.group(1)
    return None


def main() -> int:
    packages = parse_lock(CARGO_LOCK)
    registry_roots = sorted((Path.home() / ".cargo" / "registry" / "src").glob("*"))
    if not registry_roots:
        print("error: no Cargo registry sources found", file=sys.stderr)
        return 1

    texts: dict[str, LicenseText] = {}
    missing: list[tuple[Package, str | None]] = []
    registry_packages = 0

    for package in packages:
        package_dir = registry_package_dir(package, registry_roots)
        if package_dir is None:
            continue
        registry_packages += 1
        files = license_files(package_dir)
        if not files:
            missing.append((package, declared_license(package_dir)))
            continue
        for path in files:
            content = normalize(path.read_text(encoding="utf-8", errors="replace"))
            digest = hashlib.sha256(content.encode("utf-8")).hexdigest()
            entry = texts.setdefault(digest, LicenseText(digest, content))
            entry.crates.append((package.name, package.version, path.name))

    lines: list[str] = []
    lines.append("THIRD-PARTY LICENSES")
    lines.append("====================")
    lines.append("")
    lines.append(
        "Generated by tools/gen-third-party-licenses.py from Cargo.lock and the "
        "local Cargo registry."
    )
    lines.append(
        f"Processed {registry_packages} registry crates; found {len(texts)} "
        "distinct license texts."
    )
    lines.append(
        "Duplicate texts are included once and referenced by every crate that "
        "ships them."
    )
    lines.append("")

    for number, entry in enumerate(texts.values(), start=1):
        lines.append("-" * 78)
        lines.append(f"License text #{number} ({len(entry.crates)} crate license files)")
        lines.append("-" * 78)
        for name, version, file_name in entry.crates:
            lines.append(f"  {name} {version}: {file_name}")
        lines.append("")
        lines.append(entry.text)
        lines.append("")

    if missing:
        lines.append("-" * 78)
        lines.append("Crates without a license file in the registry package")
        lines.append("-" * 78)
        lines.append(
            "The license expression below is the package metadata declaration; "
            "the full text is not shipped in the crate archive."
        )
        for package, license_expression in missing:
            declared = license_expression or "unknown"
            lines.append(f"  {package.name} {package.version}: {declared}")
        lines.append("")

    OUTPUT.write_text("\n".join(lines), encoding="utf-8", newline="\n")
    print(
        f"wrote {OUTPUT} ({registry_packages} crates, "
        f"{len(texts)} license texts, {len(missing)} without a LICENSE file)"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
