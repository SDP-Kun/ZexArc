import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));

import i18n from "../i18n";
import { useArchiveStore } from "../store/useArchiveStore";
import { EncodingSwitcher } from "./EncodingSwitcher";

const ARCHIVE = "C:\\archives\\sample.zip";

const LISTING = {
  path: ARCHIVE,
  format: "zip",
  encoding: "gbk",
  entries: [],
};

/** 按真实指针顺序触发：mousedown（外部关闭判定）→ click（切换）。 */
function clickTrigger(trigger: HTMLElement): void {
  fireEvent.mouseDown(trigger);
  fireEvent.click(trigger);
}

beforeEach(async () => {
  await i18n.changeLanguage("en");
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(LISTING);
  useArchiveStore.setState({
    entries: [],
    status: "ready",
    error: null,
    archivePath: ARCHIVE,
    failedOpenPath: null,
    format: "zip",
    progress: null,
    task: null,
    viewMode: "tree",
    currentDir: "",
    encoding: "gbk",
    encodingHint: "gbk",
  });
});

afterEach(() => {
  cleanup();
  useArchiveStore.setState({ encoding: null, encodingHint: "auto" });
});

describe("EncodingSwitcher", () => {
  it("renders the current encoding and every option", () => {
    render(<EncodingSwitcher />);

    expect(
      screen.getByRole("button", { name: "Encoding: GBK" }),
    ).toBeInTheDocument();

    clickTrigger(screen.getByRole("button", { name: "Encoding: GBK" }));

    const options = screen.getAllByRole("menuitemradio");
    expect(options.map((option) => option.textContent)).toEqual([
      "Auto",
      "UTF-8",
      "GBK",
      "Big5",
      "Shift-JIS",
      "CP437",
    ]);
    expect(
      screen.getByRole("menuitemradio", { name: "GBK" }),
    ).toHaveAttribute("aria-checked", "true");
    expect(
      screen.getByRole("menuitemradio", { name: "Auto" }),
    ).toHaveAttribute("aria-checked", "false");
  });

  it("shows the boundary hint in the menu", () => {
    render(<EncodingSwitcher />);

    clickTrigger(screen.getByRole("button", { name: "Encoding: GBK" }));

    const hint = screen.getByText(/raw name bytes/);
    expect(hint).toHaveTextContent(/7z and compressed streams/);
    expect(hint).toHaveTextContent(/try another encoding/);
  });

  it("shows the boundary hint in the chinese locale too", async () => {
    await i18n.changeLanguage("zh-CN");
    render(<EncodingSwitcher />);

    clickTrigger(screen.getByRole("button", { name: "编码：GBK" }));

    const hint = screen.getByText(/原始文件名字节/);
    expect(hint).toHaveTextContent(/7z 与压缩流/);
    expect(hint).toHaveTextContent(/再试/);
  });

  it("reopens the archive with the chosen encoding", async () => {
    render(<EncodingSwitcher />);
    invokeMock.mockClear();
    invokeMock.mockResolvedValue({ ...LISTING, encoding: "big5" });

    clickTrigger(screen.getByRole("button", { name: "Encoding: GBK" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "Big5" }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("list_entries", {
        path: ARCHIVE,
        encoding: "big5",
      }),
    );
  });

  it("reopens without an override when auto is chosen", async () => {
    render(<EncodingSwitcher />);
    invokeMock.mockClear();
    invokeMock.mockResolvedValue(LISTING);

    clickTrigger(screen.getByRole("button", { name: "Encoding: GBK" }));
    fireEvent.click(screen.getByRole("menuitemradio", { name: "Auto" }));

    await waitFor(() =>
      expect(invokeMock).toHaveBeenCalledWith("list_entries", {
        path: ARCHIVE,
      }),
    );
    expect(invokeMock.mock.calls[0]?.[1]).not.toHaveProperty("encoding");
  });

  it("toggles the menu on repeated trigger clicks", () => {
    render(<EncodingSwitcher />);
    const trigger = screen.getByRole("button", { name: "Encoding: GBK" });

    clickTrigger(trigger);
    expect(screen.queryByRole("menu")).not.toBeNull();

    clickTrigger(trigger);
    expect(screen.queryByRole("menu")).toBeNull();

    clickTrigger(trigger);
    expect(screen.queryByRole("menu")).not.toBeNull();
  });

  it("keeps auto selected when auto detection reported a fixed encoding", () => {
    useArchiveStore.setState({ encoding: "utf-8", encodingHint: "auto" });
    render(<EncodingSwitcher />);

    expect(
      screen.getByRole("button", { name: "Encoding: Auto" }),
    ).toBeInTheDocument();
  });
});
