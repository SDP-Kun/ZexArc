import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { TitleBar } from "./TitleBar";

const windowMock = vi.hoisted(() => ({
  minimize: vi.fn(),
  toggleMaximize: vi.fn(),
  close: vi.fn(),
  startResizeDragging: vi.fn(),
  isMaximized: vi.fn(),
  onResized: vi.fn(),
  onCloseRequested: vi.fn(),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => windowMock,
}));

beforeEach(async () => {
  vi.clearAllMocks();
  windowMock.minimize.mockResolvedValue(undefined);
  windowMock.toggleMaximize.mockResolvedValue(undefined);
  windowMock.close.mockResolvedValue(undefined);
  windowMock.startResizeDragging.mockResolvedValue(undefined);
  windowMock.isMaximized.mockResolvedValue(false);
  windowMock.onResized.mockResolvedValue(() => undefined);
  windowMock.onCloseRequested.mockResolvedValue(() => undefined);
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

describe("TitleBar title", () => {
  it("shows the product name before an archive is open", () => {
    render(<TitleBar archivePath={null} />);

    expect(screen.getByText("ZexArch")).toBeInTheDocument();
  });

  it("shows the archive file name and the full path as tooltip", () => {
    const { rerender } = render(<TitleBar archivePath={null} />);

    rerender(<TitleBar archivePath={"C:\\archives\\sample.zip"} />);

    expect(screen.getByText("sample.zip — ZexArch")).toBeInTheDocument();
    expect(screen.getByText("sample.zip — ZexArch")).toHaveAttribute(
      "title",
      "C:\\archives\\sample.zip",
    );
  });

  it("updates when another archive is opened", () => {
    const { rerender } = render(
      <TitleBar archivePath={"C:\\archives\\sample.zip"} />,
    );

    rerender(<TitleBar archivePath={"C:\\archives\\other.tar"} />);

    expect(screen.getByText("other.tar — ZexArch")).toBeInTheDocument();
    expect(screen.queryByText("sample.zip — ZexArch")).toBeNull();
  });
});

describe("TitleBar window controls", () => {
  it("calls the matching window API for each button", () => {
    render(<TitleBar archivePath={null} />);

    fireEvent.click(screen.getByRole("button", { name: "Minimize" }));
    expect(windowMock.minimize).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Maximize" }));
    expect(windowMock.toggleMaximize).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(windowMock.close).toHaveBeenCalledTimes(1);
  });

  it("shows Restore and hides resize handles when maximized", async () => {
    windowMock.isMaximized.mockResolvedValue(true);
    const { container } = render(<TitleBar archivePath={null} />);

    expect(
      await screen.findByRole("button", { name: "Restore" }),
    ).toBeInTheDocument();
    await vi.waitFor(() => {
      expect(container.querySelectorAll("[data-resize-direction]")).toHaveLength(
        0,
      );
    });
  });

  it("marks the whole title bar, including the brand, as a native drag region", () => {
    const { container } = render(<TitleBar archivePath={null} />);
    const titlebar = container.querySelector(".zx-titlebar");
    const brand = container.querySelector(".zx-titlebar__brand");

    expect(titlebar).toHaveAttribute("data-tauri-drag-region", "deep");
    expect(titlebar).toContainElement(brand as HTMLElement);
    expect(
      container.querySelector(".zx-titlebar__drag"),
    ).not.toHaveAttribute("data-tauri-drag-region");
  });

  it("starts a resize drag from each of the eight handles", () => {
    const { container } = render(<TitleBar archivePath={null} />);
    const handles = container.querySelectorAll("[data-resize-direction]");

    expect(handles).toHaveLength(8);

    fireEvent.mouseDown(
      container.querySelector('[data-resize-direction="NorthEast"]') as Element,
    );

    expect(windowMock.startResizeDragging).toHaveBeenCalledWith("NorthEast");
  });
});

describe("TitleBar close confirmation", () => {
  it("asks before closing while a task is running", async () => {
    const onCancelRunning = vi.fn().mockResolvedValue(undefined);
    render(
      <TitleBar
        archivePath={null}
        running
        onCancelRunning={onCancelRunning}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Close" }));

    expect(windowMock.close).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(onCancelRunning).not.toHaveBeenCalled();
    expect(windowMock.close).not.toHaveBeenCalled();
  });

  it("intercepts an operating-system close request while running", async () => {
    render(<TitleBar archivePath={null} running onCancelRunning={() => undefined} />);

    await vi.waitFor(() =>
      expect(windowMock.onCloseRequested).toHaveBeenCalled(),
    );
    const handler = windowMock.onCloseRequested.mock.calls[0]?.[0] as (
      event: { preventDefault: () => void },
    ) => void;
    const event = { preventDefault: vi.fn() };

    act(() => handler(event));

    expect(event.preventDefault).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(windowMock.close).not.toHaveBeenCalled();
  });

  it("cancels the running task and closes after confirmation", async () => {
    const onCancelRunning = vi.fn().mockResolvedValue(undefined);
    render(
      <TitleBar
        archivePath={null}
        running
        onCancelRunning={onCancelRunning}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.click(screen.getByRole("button", { name: "Close anyway" }));

    await vi.waitFor(() => expect(windowMock.close).toHaveBeenCalledTimes(1));
    expect(onCancelRunning).toHaveBeenCalledTimes(1);
  });
});
