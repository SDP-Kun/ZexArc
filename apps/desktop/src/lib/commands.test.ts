import { open } from "@tauri-apps/plugin-dialog";
import { afterEach, expect, it, vi } from "vitest";

import {
  OPEN_REQUEST_EVENT,
  SUPPORTED_ARCHIVE_EXTENSIONS,
  extractArchive,
  firstSupportedArchivePath,
  isSupportedArchivePath,
  listEntries,
  onOpenRequest,
  openEntry,
  pickArchive,
  takeStartupPath,
  toArchiveErrorDto,
} from "./commands";

const { invokeMock, listenMock } = vi.hoisted(() => ({
  invokeMock: vi.fn(),
  listenMock: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({ listen: listenMock }));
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

const LISTING = {
  path: "C:\\a\\secret.7z",
  format: "7z",
  encoding: "utf-8",
  entries: [],
};

it("passes the password to list_entries when provided", async () => {
  invokeMock.mockResolvedValueOnce(LISTING);

  await listEntries("C:\\a\\secret.7z", "hunter2");

  expect(invokeMock).toHaveBeenCalledWith("list_entries", {
    path: "C:\\a\\secret.7z",
    password: "hunter2",
  });
});

it("does not send a password key when opening without one", async () => {
  invokeMock.mockResolvedValueOnce(LISTING);

  await listEntries("C:\\a\\secret.7z");

  expect(invokeMock).toHaveBeenCalledWith("list_entries", {
    path: "C:\\a\\secret.7z",
  });
  expect(invokeMock.mock.calls[0]?.[1]).not.toHaveProperty("password");
});

it("forwards the password inside the extract request", async () => {
  invokeMock.mockResolvedValueOnce({
    written: 0,
    skipped: 0,
    bytes: 0,
    renamed: [],
  });

  await extractArchive("C:\\a\\secret.zip", {
    dest: "D:\\out",
    task_id: 7,
    password: "hunter2",
  });

  expect(invokeMock).toHaveBeenCalledWith("extract_archive", {
    path: "C:\\a\\secret.zip",
    request: { dest: "D:\\out", task_id: 7, password: "hunter2" },
  });
});

it("forwards the filename encoding override to list_entries", async () => {
  invokeMock.mockResolvedValueOnce(LISTING);

  await listEntries("C:\\a\\secret.7z", undefined, "gbk");

  expect(invokeMock).toHaveBeenCalledWith("list_entries", {
    path: "C:\\a\\secret.7z",
    encoding: "gbk",
  });
});

it("does not send an encoding key when the override is auto", async () => {
  invokeMock.mockResolvedValueOnce(LISTING);

  await listEntries("C:\\a\\secret.7z", undefined, "auto");

  expect(invokeMock).toHaveBeenCalledWith("list_entries", {
    path: "C:\\a\\secret.7z",
  });
  expect(invokeMock.mock.calls[0]?.[1]).not.toHaveProperty("encoding");
});

it("forwards the filename encoding override to open_entry", async () => {
  invokeMock.mockResolvedValueOnce(undefined);

  await openEntry("C:\\a\\secret.zip", "readme.txt", false, "hunter2", "gbk");

  expect(invokeMock).toHaveBeenCalledWith("open_entry", {
    archive: "C:\\a\\secret.zip",
    entry: "readme.txt",
    allowExecute: false,
    password: "hunter2",
    encoding: "gbk",
  });
});

it("does not send an encoding key to open_entry when the override is auto", async () => {
  invokeMock.mockResolvedValueOnce(undefined);

  await openEntry("C:\\a\\secret.zip", "readme.txt", false);

  expect(invokeMock).toHaveBeenCalledWith("open_entry", {
    archive: "C:\\a\\secret.zip",
    entry: "readme.txt",
    allowExecute: false,
  });
  expect(invokeMock.mock.calls[0]?.[1]).not.toHaveProperty("encoding");
});

it("takes the startup path from the backend", async () => {
  invokeMock.mockResolvedValueOnce("C:\\a\\startup.zip");

  await expect(takeStartupPath()).resolves.toBe("C:\\a\\startup.zip");
  expect(invokeMock).toHaveBeenCalledWith("take_startup_path");
});

it("reads an absent startup path as null", async () => {
  invokeMock.mockResolvedValueOnce(null);

  await expect(takeStartupPath()).resolves.toBeNull();
});

it("subscribes to open requests on the documented event", async () => {
  const unlisten = vi.fn();
  listenMock.mockResolvedValueOnce(unlisten);
  const handler = vi.fn();

  const stop = await onOpenRequest(handler);

  expect(OPEN_REQUEST_EVENT).toBe("zex://open-request");
  expect(listenMock).toHaveBeenCalledWith(OPEN_REQUEST_EVENT, expect.any(Function));
  const listener = listenMock.mock.calls[0]?.[1] as (event: {
    payload: string;
  }) => void;
  listener({ payload: "C:\\a\\second.zip" });
  expect(handler).toHaveBeenCalledWith("C:\\a\\second.zip");
  expect(stop).toBe(unlisten);
});
