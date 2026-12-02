import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { useState } from "react";

import i18n from "../i18n";
import type { Entry } from "../lib/types";
import type { ViewMode } from "../lib/viewMode";
import { ArchiveView } from "./ArchiveView";

const originalClientHeight = Object.getOwnPropertyDescriptor(
  Element.prototype,
  "clientHeight",
);

function entry(path: string, isDir = false): Entry {
  return {
    path,
    size: isDir ? 0 : 10,
    compressed: isDir ? null : 5,
    mtime: null,
    mtime_kind: "unix",
    is_dir: isDir,
    encrypted: false,
  };
}

const ENTRIES = [
  entry("alpha/", true),
  entry("alpha/one.txt"),
  entry("alpha/b/", true),
  entry("alpha/b/two.txt"),
  entry("beta/", true),
  entry("beta/three.txt"),
  entry("empty/", true),
  entry("root.txt"),
];

function Harness({ initialMode = "tree" }: { initialMode?: ViewMode }) {
  const [mode, setMode] = useState<ViewMode>(initialMode);
  const [dir, setDir] = useState("");

  return (
    <>
      <button type="button" onClick={() => setMode("tree")}>
        test-tree
      </button>
      <button type="button" onClick={() => setMode("browser")}>
        test-browser
      </button>
      <ArchiveView
        entries={ENTRIES}
        archiveName="sample.zip"
        viewMode={mode}
        currentDir={dir}
        onNavigate={setDir}
        onOpenEntry={() => undefined}
        onExtractEntry={() => undefined}
      />
    </>
  );
}

beforeEach(async () => {
  Object.defineProperty(Element.prototype, "clientHeight", {
    configurable: true,
    get: () => 640,
  });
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

describe("ArchiveView tree mode", () => {
  it("shows the sidebar and only the direct children of the root", async () => {
    render(<Harness />);

    const sidebar = screen.getByRole("complementary");
    expect(
      within(sidebar).getByRole("button", { name: "alpha" }),
    ).toBeInTheDocument();

    expect(await screen.findByText("alpha/")).toBeInTheDocument();
    expect(screen.getByText("beta/")).toBeInTheDocument();
    expect(screen.getByText("root.txt")).toBeInTheDocument();
    expect(screen.queryByText("one.txt")).toBeNull();
  });

  it("filters the table when a directory is selected", async () => {
    render(<Harness />);

    const sidebar = screen.getByRole("complementary");
    fireEvent.click(within(sidebar).getByRole("button", { name: "alpha" }));

    expect(await screen.findByText("one.txt")).toBeInTheDocument();
    expect(screen.getByText("b/")).toBeInTheDocument();
    expect(screen.queryByText("root.txt")).toBeNull();
  });

  it("navigates when a directory row is double-clicked", async () => {
    render(<Harness />);

    fireEvent.doubleClick(await screen.findByText("alpha/"));

    expect(await screen.findByText("one.txt")).toBeInTheDocument();
    expect(screen.queryByText("root.txt")).toBeNull();
  });
});

describe("ArchiveView browser mode", () => {
  it("hides the sidebar and navigates by double-click", async () => {
    render(<Harness initialMode="browser" />);

    expect(screen.queryByRole("complementary")).toBeNull();

    const breadcrumbs = screen.getByRole("navigation");
    expect(
      within(breadcrumbs).getByRole("button", { name: "sample.zip" }),
    ).toHaveAttribute("aria-current", "location");

    fireEvent.doubleClick(await screen.findByText("alpha/"));

    expect(
      within(screen.getByRole("navigation")).getByRole("button", {
        name: "alpha",
      }),
    ).toHaveAttribute("aria-current", "location");
    expect(await screen.findByText("one.txt")).toBeInTheDocument();
    expect(screen.queryByText("root.txt")).toBeNull();
  });

  it("does not navigate when a file row is double-clicked", async () => {
    render(<Harness initialMode="browser" />);

    fireEvent.doubleClick(await screen.findByText("root.txt"));

    expect(
      within(screen.getByRole("navigation")).getByRole("button", {
        name: "sample.zip",
      }),
    ).toHaveAttribute("aria-current", "location");
  });

  it("keeps the current directory when switching views", async () => {
    render(<Harness />);

    const sidebar = screen.getByRole("complementary");
    fireEvent.click(within(sidebar).getByRole("button", { name: "alpha" }));

    fireEvent.click(screen.getByRole("button", { name: "test-browser" }));
    expect(screen.queryByRole("complementary")).toBeNull();
    expect(
      within(screen.getByRole("navigation")).getByRole("button", {
        name: "alpha",
      }),
    ).toHaveAttribute("aria-current", "location");
    expect(await screen.findByText("one.txt")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "test-tree" }));
    expect(
      within(screen.getByRole("complementary")).getByRole("button", {
        name: "alpha",
      }),
    ).toHaveAttribute("aria-current", "location");
    expect(await screen.findByText("one.txt")).toBeInTheDocument();
  });

  it("shows the empty folder hint", () => {
    render(<Harness />);

    const sidebar = screen.getByRole("complementary");
    fireEvent.click(within(sidebar).getByRole("button", { name: "empty" }));

    expect(screen.getByText("This folder is empty")).toBeInTheDocument();
  });
});
