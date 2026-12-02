import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { buildTree } from "../lib/tree";
import type { Entry } from "../lib/types";
import { DirectoryTree } from "./DirectoryTree";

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

const ROOT = buildTree([
  entry("alpha/", true),
  entry("alpha/one.txt"),
  entry("alpha/b/", true),
  entry("alpha/b/two.txt"),
  entry("alpha/b/c/", true),
  entry("alpha/b/c/three.txt"),
  entry("beta/", true),
  entry("root.txt"),
]);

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

describe("DirectoryTree", () => {
  it("expands the root and first level by default", () => {
    render(
      <DirectoryTree
        root={ROOT}
        rootLabel="sample.zip"
        currentDir=""
        onSelect={() => undefined}
      />,
    );

    expect(
      screen.getByRole("button", { name: "sample.zip" }),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "alpha" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "beta" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "b" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "c" })).toBeNull();
  });

  it("collapses and expands a directory without selecting it", () => {
    const onSelect = vi.fn();
    render(
      <DirectoryTree
        root={ROOT}
        rootLabel="sample.zip"
        currentDir=""
        onSelect={onSelect}
      />,
    );

    fireEvent.click(
      screen.getByRole("button", { name: "Collapse alpha" }),
    );
    expect(screen.queryByRole("button", { name: "b" })).toBeNull();
    expect(onSelect).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Expand alpha" }));
    expect(screen.getByRole("button", { name: "b" })).toBeInTheDocument();
  });

  it("selects a directory from its label", () => {
    const onSelect = vi.fn();
    render(
      <DirectoryTree
        root={ROOT}
        rootLabel="sample.zip"
        currentDir=""
        onSelect={onSelect}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "beta" }));

    expect(onSelect).toHaveBeenCalledWith("beta");
  });

  it("marks the current directory and expands its ancestors", () => {
    render(
      <DirectoryTree
        root={ROOT}
        rootLabel="sample.zip"
        currentDir="alpha/b/c"
        onSelect={() => undefined}
      />,
    );

    const current = screen.getByRole("button", { name: "c" });
    expect(current).toHaveAttribute("aria-current", "location");
    expect(screen.queryByText("three.txt")).toBeNull();
  });

  it("expands ancestors when the current directory changes", () => {
    const { rerender } = render(
      <DirectoryTree
        root={ROOT}
        rootLabel="sample.zip"
        currentDir=""
        onSelect={() => undefined}
      />,
    );

    expect(screen.queryByRole("button", { name: "c" })).toBeNull();

    rerender(
      <DirectoryTree
        root={ROOT}
        rootLabel="sample.zip"
        currentDir="alpha/b/c"
        onSelect={() => undefined}
      />,
    );

    expect(screen.getByRole("button", { name: "c" })).toHaveAttribute(
      "aria-current",
      "location",
    );
  });

  it("renders a bounded DOM window for 100k directories", async () => {
    const entries = Array.from({ length: 100_000 }, (_, index) =>
      entry(`dir-${String(index).padStart(6, "0")}/`, true),
    );
    const root = buildTree(entries);

    render(
      <DirectoryTree
        root={root}
        rootLabel="huge.zip"
        currentDir=""
        onSelect={() => undefined}
      />,
    );

    await waitFor(() => {
      expect(document.querySelectorAll("[data-tree-row]").length).toBeGreaterThan(
        0,
      );
    });
    expect(
      document.querySelectorAll("[data-tree-row]").length,
    ).toBeLessThan(100);
  });
});
