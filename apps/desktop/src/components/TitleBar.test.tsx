import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { ResizeHandles, TitleBar } from "./TitleBar";

const windowMock = vi.hoisted(() => ({
  minimize: vi.fn(),
  toggleMaximize: vi.fn(),
  close: vi.fn(),
  startResizeDragging: vi.fn(),
  isMaximized: vi.fn(),
  onResized: vi.fn(),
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

  it("shows Restore when the window is already maximized", async () => {
    windowMock.isMaximized.mockResolvedValue(true);

    render(<TitleBar archivePath={null} />);

    expect(
      await screen.findByRole("button", { name: "Restore" }),
    ).toBeInTheDocument();
  });

  it("toggles maximize when the drag region is double-clicked", () => {
    const { container } = render(<TitleBar archivePath={null} />);
    const dragRegion = container.querySelector("[data-tauri-drag-region]");

    expect(dragRegion).not.toBeNull();
    fireEvent.doubleClick(dragRegion as Element);

    expect(windowMock.toggleMaximize).toHaveBeenCalledTimes(1);
  });

  it("starts a resize drag from each of the eight handles", () => {
    const { container } = render(
      <>
        <TitleBar archivePath={null} />
        <ResizeHandles />
      </>,
    );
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
