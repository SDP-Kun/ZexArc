import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { AppHeader } from "./AppHeader";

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

describe("AppHeader brand", () => {
  it("shows ZexArch in English", () => {
    render(<AppHeader archivePath={null} />);

    expect(screen.getByText("ZexArch")).toBeInTheDocument();
  });

  it("shows 方寸 in Chinese", async () => {
    await i18n.changeLanguage("zh-CN");

    render(<AppHeader archivePath={null} />);

    expect(screen.getByText("方寸")).toBeInTheDocument();
    expect(screen.queryByText("ZexArch")).toBeNull();
  });
});

describe("AppHeader title", () => {
  it("shows no title before an archive is open", () => {
    const { container } = render(<AppHeader archivePath={null} />);

    expect(container.querySelector(".zx-appheader__title")).toBeNull();
  });

  it("shows only the archive file name and the full path as tooltip", () => {
    const { rerender } = render(<AppHeader archivePath={null} />);

    rerender(<AppHeader archivePath={"C:\\archives\\sample.zip"} />);

    const title = screen.getByText("sample.zip");
    expect(title).toHaveAttribute("title", "C:\\archives\\sample.zip");
    expect(screen.queryByText("sample.zip — ZexArch")).toBeNull();
  });

  it("updates when another archive is opened", () => {
    const { rerender } = render(
      <AppHeader archivePath={"C:\\archives\\sample.zip"} />,
    );

    rerender(<AppHeader archivePath={"C:\\archives\\other.tar"} />);

    expect(screen.getByText("other.tar")).toBeInTheDocument();
    expect(screen.queryByText("sample.zip")).toBeNull();
  });
});

describe("AppHeader actions", () => {
  it("reports open and extract clicks", () => {
    const onOpen = vi.fn();
    const onExtract = vi.fn();

    render(
      <AppHeader
        archivePath={null}
        canExtract
        onOpen={onOpen}
        onExtract={onExtract}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    fireEvent.click(screen.getByRole("button", { name: "Extract to…" }));

    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(onExtract).toHaveBeenCalledTimes(1);
  });

  it("hides the actions on the settings page", () => {
    render(<AppHeader archivePath={null} showActions={false} />);

    expect(screen.queryByRole("button", { name: "Open" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Extract to…" })).toBeNull();
  });
});

describe("AppHeader window controls", () => {
  it("calls the matching window API for each button", () => {
    render(<AppHeader archivePath={null} />);

    fireEvent.click(screen.getByRole("button", { name: "Minimize" }));
    expect(windowMock.minimize).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Maximize" }));
    expect(windowMock.toggleMaximize).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(windowMock.close).toHaveBeenCalledTimes(1);
  });

  it("shows Restore and hides resize handles when maximized", async () => {
    windowMock.isMaximized.mockResolvedValue(true);
    const { container } = render(<AppHeader archivePath={null} />);

    expect(
      await screen.findByRole("button", { name: "Restore" }),
    ).toBeInTheDocument();
    await vi.waitFor(() => {
      expect(container.querySelectorAll("[data-resize-direction]")).toHaveLength(
        0,
      );
    });
  });

  it("marks the whole header, including the brand, as a native drag region", () => {
    const { container } = render(<AppHeader archivePath={null} />);
    const header = container.querySelector(".zx-appheader");
    const brand = container.querySelector(".zx-brand");

    expect(header).toHaveAttribute("data-tauri-drag-region", "deep");
    expect(header).toContainElement(brand as HTMLElement);
    expect(container.querySelector(".zx-appheader__drag")).not.toHaveAttribute(
      "data-tauri-drag-region",
    );
  });

  it("starts a resize drag from each of the eight handles", () => {
    const { container } = render(<AppHeader archivePath={null} />);
    const handles = container.querySelectorAll("[data-resize-direction]");

    expect(handles).toHaveLength(8);

    fireEvent.mouseDown(
      container.querySelector('[data-resize-direction="NorthEast"]') as Element,
    );

    expect(windowMock.startResizeDragging).toHaveBeenCalledWith("NorthEast");
  });
});

describe("AppHeader close confirmation", () => {
  it("asks before closing while a task is running", async () => {
    const onCancelRunning = vi.fn().mockResolvedValue(undefined);
    render(
      <AppHeader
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
    render(
      <AppHeader archivePath={null} running onCancelRunning={() => undefined} />,
    );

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
      <AppHeader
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
