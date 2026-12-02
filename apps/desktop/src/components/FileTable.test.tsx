import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import type { Entry } from "../lib/types";
import { FileTable, computeWindow } from "./FileTable";

const originalClientHeight = Object.getOwnPropertyDescriptor(
  Element.prototype,
  "clientHeight",
);

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
  if (originalClientHeight !== undefined) {
    Object.defineProperty(
      Element.prototype,
      "clientHeight",
      originalClientHeight,
    );
  }
});

function makeEntries(count: number): Entry[] {
  return Array.from({ length: count }, (_, index) => ({
    path: `dir/file-${String(index).padStart(6, "0")}.bin`,
    size: 1024 + index,
    compressed: Math.floor((1024 + index) * 0.4),
    mtime: 1_764_500_000 - index,
    mtime_kind: "unix",
    is_dir: false,
    encrypted: false,
  }));
}

const MENU_ENTRIES: Entry[] = [
  {
    path: "alpha.txt",
    size: 10,
    compressed: 5,
    mtime: null,
    mtime_kind: "unix",
    is_dir: false,
    encrypted: false,
  },
  {
    path: "folder",
    size: 0,
    compressed: null,
    mtime: null,
    mtime_kind: "unix",
    is_dir: true,
    encrypted: false,
  },
];

const UNKNOWN_SIZE_ENTRIES: Entry[] = [
  {
    path: "stream.txt",
    size: null,
    compressed: 42,
    mtime: null,
    mtime_kind: "unix",
    is_dir: false,
    encrypted: false,
  },
];

function mockViewportHeight(): void {
  Object.defineProperty(Element.prototype, "clientHeight", {
    configurable: true,
    get: () => 640,
  });
}

it("never returns more rows than viewport plus overscan", () => {
  const { start, end } = computeWindow(100_000, 32, 640, 12);
  expect(end - start).toBeLessThanOrEqual(20 + 12 * 2);
});

it("clamps at the end of the list", () => {
  const { start, end } = computeWindow(100_000, 32, 640, 12);
  expect(end).toBeLessThanOrEqual(100_000);
  expect(start).toBeGreaterThanOrEqual(0);
});

it("returns an empty window for an empty list", () => {
  expect(computeWindow(0, 32, 640, 12)).toEqual({ start: 0, end: 0 });
});

it("renders a bounded DOM window for 100k entries", async () => {
  mockViewportHeight();

  render(<FileTable entries={makeEntries(100_000)} />);

  await waitFor(() => {
    expect(document.querySelectorAll("[data-row]").length).toBeGreaterThan(0);
  });
  expect(document.querySelectorAll("[data-row]").length).toBeLessThanOrEqual(
    80,
  );
});

describe("unknown size", () => {
  it("shows a dash for the size and no ratio", async () => {
    mockViewportHeight();

    render(<FileTable entries={UNKNOWN_SIZE_ENTRIES} />);

    const name = await screen.findByText("stream.txt");
    const row = name.closest("[data-row]");
    expect(row).not.toBeNull();

    const cells = row?.querySelectorAll('[role="cell"]');
    // 第 2 列是大小，第 4 列是压缩比。
    expect(cells?.[1]).toHaveTextContent("—");
    expect(cells?.[3]).toHaveTextContent("—");
    expect(row?.textContent).not.toContain("%");
  });
});

describe("open entry", () => {
  it("opens a file from the context menu", async () => {
    mockViewportHeight();
    const onOpenEntry = vi.fn();

    render(<FileTable entries={MENU_ENTRIES} onOpenEntry={onOpenEntry} />);

    fireEvent.contextMenu(await screen.findByText("alpha.txt"), {
      clientX: 10,
      clientY: 10,
    });
    fireEvent.click(screen.getByRole("menuitem", { name: "Open" }));

    expect(onOpenEntry).toHaveBeenCalledWith(MENU_ENTRIES[0]);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("opens a file on double click", async () => {
    mockViewportHeight();
    const onOpenEntry = vi.fn();
    const onOpenDir = vi.fn();

    render(
      <FileTable
        entries={MENU_ENTRIES}
        onOpenEntry={onOpenEntry}
        onOpenDir={onOpenDir}
      />,
    );

    fireEvent.doubleClick(await screen.findByText("alpha.txt"));
    expect(onOpenEntry).toHaveBeenCalledWith(MENU_ENTRIES[0]);
    expect(onOpenDir).not.toHaveBeenCalled();
  });

  it("navigates a directory on double click instead of opening it", async () => {
    mockViewportHeight();
    const onOpenEntry = vi.fn();
    const onOpenDir = vi.fn();

    render(
      <FileTable
        entries={MENU_ENTRIES}
        onOpenEntry={onOpenEntry}
        onOpenDir={onOpenDir}
      />,
    );

    fireEvent.doubleClick(await screen.findByText("folder/"));
    expect(onOpenDir).toHaveBeenCalledWith("folder");
    expect(onOpenEntry).not.toHaveBeenCalled();
  });

  it("does not offer Open for a directory row", async () => {
    mockViewportHeight();

    render(<FileTable entries={MENU_ENTRIES} />);

    fireEvent.contextMenu(await screen.findByText("folder/"), {
      clientX: 10,
      clientY: 10,
    });

    expect(screen.queryByRole("menuitem", { name: "Open" })).toBeNull();
  });
});

describe("context menu", () => {
  it("opens at the cursor for a file and extracts that entry", async () => {
    mockViewportHeight();
    const onExtractEntry = vi.fn();

    render(
      <FileTable entries={MENU_ENTRIES} onExtractEntry={onExtractEntry} />,
    );

    const row = await screen.findByText("alpha.txt");
    fireEvent.contextMenu(row, { clientX: 40, clientY: 50 });

    const menu = screen.getByRole("menu");
    expect(menu).toHaveStyle({ left: "40px", top: "50px" });

    fireEvent.click(
      screen.getByRole("menuitem", { name: "Extract this item…" }),
    );

    expect(onExtractEntry).toHaveBeenCalledWith(MENU_ENTRIES[0]);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("offers folder extraction for a directory row", async () => {
    mockViewportHeight();

    render(
      <FileTable entries={MENU_ENTRIES} onExtractEntry={() => undefined} />,
    );

    const row = await screen.findByText("folder/");
    fireEvent.contextMenu(row, { clientX: 10, clientY: 10 });

    expect(
      screen.getByRole("menuitem", { name: "Extract this folder…" }),
    ).toBeInTheDocument();
  });

  it("closes on Escape", async () => {
    mockViewportHeight();

    render(
      <FileTable entries={MENU_ENTRIES} onExtractEntry={() => undefined} />,
    );

    fireEvent.contextMenu(await screen.findByText("alpha.txt"), {
      clientX: 10,
      clientY: 10,
    });
    expect(screen.getByRole("menu")).toBeInTheDocument();

    fireEvent.keyDown(document, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("closes on an outside pointer press", async () => {
    mockViewportHeight();

    render(
      <FileTable entries={MENU_ENTRIES} onExtractEntry={() => undefined} />,
    );

    fireEvent.contextMenu(await screen.findByText("alpha.txt"), {
      clientX: 10,
      clientY: 10,
    });

    fireEvent.mouseDown(document.body);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("closes on scroll", async () => {
    mockViewportHeight();

    render(
      <FileTable entries={MENU_ENTRIES} onExtractEntry={() => undefined} />,
    );

    fireEvent.contextMenu(await screen.findByText("alpha.txt"), {
      clientX: 10,
      clientY: 10,
    });

    fireEvent.scroll(screen.getByRole("table"));
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("clears the menu when the entries change", async () => {
    mockViewportHeight();
    const { rerender } = render(
      <FileTable entries={MENU_ENTRIES} onExtractEntry={() => undefined} />,
    );

    fireEvent.contextMenu(await screen.findByText("alpha.txt"), {
      clientX: 10,
      clientY: 10,
    });
    expect(screen.getByRole("menu")).toBeInTheDocument();

    rerender(
      <FileTable
        entries={[...MENU_ENTRIES]}
        onExtractEntry={() => undefined}
      />,
    );

    expect(screen.queryByRole("menu")).toBeNull();
  });
});
