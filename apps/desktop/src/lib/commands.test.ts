import { open } from "@tauri-apps/plugin-dialog";
import { afterEach, expect, it, vi } from "vitest";

import {
  SUPPORTED_ARCHIVE_EXTENSIONS,
  firstSupportedArchivePath,
  isSupportedArchivePath,
  pickArchive,
  toArchiveErrorDto,
} from "./commands";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

afterEach(() => {
  vi.restoreAllMocks();
});

it("covers exactly the supported archive extensions", () => {
  expect([...SUPPORTED_ARCHIVE_EXTENSIONS]).toEqual([
    ".zip",
    ".tar",
    ".tgz",
    ".tar.gz",
    ".gz",
    ".bz2",
    ".tar.bz2",
    ".tbz2",
    ".xz",
    ".tar.xz",
    ".txz",
    ".zst",
    ".tar.zst",
    ".7z",
    ".rar",
  ]);
});

const ACCEPTED_FILENAMES = [
  "sample.zip",
  "sample.tar",
  "sample.tgz",
  "sample.tar.gz",
  "notes.gz",
  "notes.bz2",
  "sample.tar.bz2",
  "sample.tbz2",
  "notes.xz",
  "sample.tar.xz",
  "sample.txz",
  "notes.zst",
  "sample.tar.zst",
  "sample.7z",
  "sample.rar",
];

it.each(ACCEPTED_FILENAMES)("accepts %s case-insensitively", (name) => {
  expect(isSupportedArchivePath(`C:\\a\\${name}`)).toBe(true);
  expect(isSupportedArchivePath(`/tmp/${name.toUpperCase()}`)).toBe(true);
});

it.each([
  "notes.txt",
  "sample.zip.txt",
  "sample.notzip",
  "sample.gz.bak",
  "README",
])("rejects unsupported file %s", (name) => {
  expect(isSupportedArchivePath(`C:\\a\\${name}`)).toBe(false);
});

it("takes the first supported path from a drop", () => {
  expect(
    firstSupportedArchivePath([
      "C:\\a\\notes.txt",
      "C:\\a\\first.tar.gz",
      "C:\\a\\second.7z",
    ]),
  ).toBe("C:\\a\\first.tar.gz");
  expect(firstSupportedArchivePath(["C:\\a\\notes.txt"])).toBeNull();
});

it("offers the shared extension list in the open dialog", async () => {
  vi.mocked(open).mockResolvedValue(null);

  await pickArchive("Open archive", "All supported archives");

  expect(open).toHaveBeenCalledWith({
    title: "Open archive",
    multiple: false,
    directory: false,
    filters: [
      {
        name: "All supported archives",
        extensions: SUPPORTED_ARCHIVE_EXTENSIONS.map((extension) =>
          extension.slice(1),
        ),
      },
    ],
  });
});

it("drops detail from command errors", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);

  expect(
    toArchiveErrorDto({
      kind: "Corrupt",
      entry: "nested/中文.txt",
      detail: "internal decoder stack",
    }),
  ).toEqual({ kind: "Corrupt", entry: "nested/中文.txt" });
});

it("maps unknown failures to Io", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);

  expect(toArchiveErrorDto("boom")).toEqual({ kind: "Io", entry: null });
});
