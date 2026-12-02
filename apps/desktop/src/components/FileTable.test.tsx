import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";

import type { Entry } from "../lib/types";
import { FileTable, computeWindow } from "./FileTable";

const originalClientHeight = Object.getOwnPropertyDescriptor(
  Element.prototype,
  "clientHeight",
);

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
  Object.defineProperty(Element.prototype, "clientHeight", {
    configurable: true,
    get: () => 640,
  });

  render(<FileTable entries={makeEntries(100_000)} />);

  await waitFor(() => {
    expect(document.querySelectorAll("[data-row]").length).toBeGreaterThan(0);
  });
  expect(document.querySelectorAll("[data-row]").length).toBeLessThanOrEqual(
    80,
  );
});
