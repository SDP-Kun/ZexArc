# RAR test fixtures

Windows-only generation, using WinRAR's console tool. The archives are committed so CI never needs WinRAR.

```powershell
$rar = "C:\Program Files\WinRAR\Rar.exe"
Push-Location testdata\rar\src
& $rar a -idq ..\sample.rar hello.txt nested 中文名.txt
& $rar a -idq -psecret ..\sample_encrypted.rar hello.txt
Pop-Location
```

Contents:

- `sample.rar` — `hello.txt` (9 bytes, `hello rar`), `nested/b.txt` (6 bytes,
  `nested`), `中文名.txt` (8 bytes; the payload is the GBK encoding of
  `中文内容`), plus the explicit `nested` directory entry WinRAR records.
- `sample_encrypted.rar` — `hello.txt` (9 bytes, encrypted with password
  `secret`).

The fixtures are data only; the project does not ship or invoke WinRAR.

## License

The RAR reader uses `unrar-rs`, a read-only Rust port of the UnRAR engine.
The UnRAR license allows handling existing RAR archives but forbids building
a RAR-compatible archiver or recreating the proprietary RAR compression
algorithm, so this project only reads RAR archives.

> UnRAR source code may be used in any software to handle
> RAR archives without limitations free of charge, but cannot be
> used to develop RAR (WinRAR) compatible archiver and to
> re-create RAR compression algorithm, which is proprietary.
> Distribution of modified UnRAR source code in separate form
> or as a part of other software is permitted, provided that
> full text of this paragraph, starting from "UnRAR source code"
> words, is included in license, or in documentation if license
> is not available, and in source code comments of resulting package.
