# Third-party notices

ZexArch is licensed under MIT OR Apache-2.0. It links the third-party Rust
crates listed below. This file records their licenses and attributions; it is
not a substitute for the full license texts shipped by each package.

The full MIT and Apache-2.0 texts are in [`LICENSE-MIT`](LICENSE-MIT) and
[`LICENSE-APACHE`](LICENSE-APACHE). The installer also ships
[`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt), which collects one copy
of every license file found in the registry packages listed in `Cargo.lock`
(duplicates are grouped) and lists crates that ship no license file with their
declared SPDX expression. Regenerate it after changing dependencies:

```bash
python tools/gen-third-party-licenses.py
```

The BSD, Zlib, bzip2 and UnRAR texts are included in the corresponding package
sources (usable from crates.io).

## unrar-rs 0.16.10

- Project: <https://github.com/scryer-media/rarpar>
- License: Apache License 2.0, with the UnRAR restriction below.
- The RAR engine is a Rust port of RARLAB's UnRAR source. Copyrights to the
  original UnRAR code are owned by Alexander Roshal. The port and its
  supporting crates (`ppmd-turbo` 0.2.3, `reedsolomon-rs` 0.5.0) are by the
  unrar-rs/rarpar contributors and are Apache-2.0 licensed.
- ZexArch uses only the read/extract API. It never creates or rewrites RAR
  archives.

The `unrar-rs` license contains this further condition:

> UnRAR source code may be used in any software to handle
> RAR archives without limitations free of charge, but cannot be
> used to develop RAR (WinRAR) compatible archiver and to
> re-create RAR compression algorithm, which is proprietary.
> Distribution of modified UnRAR source code in separate form
> or as a part of other software is permitted, provided that
> full text of this paragraph, starting from "UnRAR source code"
> words, is included in license, or in documentation if license
> is not available, and in source code comments of resulting package.

The `unrar-rs` license also states: "A binary distribution must include this
file." The exact license text is copied verbatim to
[`THIRD-PARTY-NOTICES/unrar-rs-LICENSE.txt`](THIRD-PARTY-NOTICES/unrar-rs-LICENSE.txt).
The NSIS bundle ships that file, this notice, `THIRD-PARTY-LICENSES.txt`,
`LICENSE-MIT` and `LICENSE-APACHE` in the installation directory next to the
executable; see `apps/desktop/src-tauri/tauri.conf.json`.

## Archive readers

| Crate | Version | License | Attribution / notes |
| --- | --- | --- | --- |
| `zip` | 2.6.1 | MIT | zip-rs contributors |
| `tar` | 0.4.46 | MIT OR Apache-2.0 | tar-rs contributors |
| `sevenz-rust2` | 0.27.0 | Apache-2.0 | sevenz-rust2 contributors |
| `lzma-rust2` | 0.26.0 | Apache-2.0 | lzma-rust2 contributors (pure-Rust LZMA / LZMA2) |
| `xz2` | 0.1.7 | MIT OR Apache-2.0 | xz2-rs contributors |
| `lzma-sys` | 0.1.20 | MIT OR Apache-2.0 | Bundles liblzma from XZ Utils; liblzma is in the public domain. |
| `zstd` | 0.14.5 | BSD-3-Clause | zstd-rs contributors |
| `zstd-safe` | 8.4.0 | BSD-3-Clause | zstd-rs contributors |
| `zstd-sys` | 2.2.0+zstd.1.6.0 | BSD-3-Clause AND BSD-2-Clause | Bundles Facebook's Zstandard C library. |
| `bzip2` | 0.6.1 | MIT OR Apache-2.0 | bzip2-rs contributors |
| `libbz2-rs-sys` | 0.2.7 | bzip2-1.0.6 | Rust translation of libbzip2; Copyright (C) 1996-2021 Julian R Seward and contributors. |
| `flate2` | 1.1.11 | MIT OR Apache-2.0 | flate2-rs contributors |
| `miniz_oxide` | 0.8.9 / 0.9.1 | MIT OR Zlib OR Apache-2.0 | miniz_oxide contributors |

## Desktop and icon tooling

| Crate | Version | License | Attribution / notes |
| --- | --- | --- | --- |
| `tauri` | 2.13.0 | Apache-2.0 OR MIT | Tauri contributors |
| `tauri-plugin-single-instance` | 2.5.5 | Apache-2.0 OR MIT | Tauri contributors; forwards a second launch's archive path to the running instance. |
| `resvg` | 0.45.1 | Apache-2.0 OR MIT | resvg contributors |
| `tiny-skia` | 0.11.4 | BSD-3-Clause | tiny-skia contributors |
| `png` | 0.18.1 | MIT OR Apache-2.0 | image-png contributors |
| `ico` | 0.6.0 | MIT | ico-rs contributors |

## Mozilla Public License 2.0 components

The following transitive dependencies are licensed under MPL-2.0. They are
used unmodified; their source is available from crates.io and their upstream
repositories.

| Crate | Version | License |
| --- | --- | --- |
| `cssparser` | 0.38.0 | MPL-2.0 |
| `cssparser-macros` | 0.7.1 | MPL-2.0 |
| `dtoa-short` | 0.3.5 | MPL-2.0 |
| `option-ext` | 0.2.0 | MPL-2.0 |
| `selectors` | 0.41.0 | MPL-2.0 |

These are pulled in through Tauri's dependency tree (`dom_query`, `dirs`), not
through the format readers.
