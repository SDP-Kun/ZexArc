import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it } from "vitest";

import i18n from "../i18n";
import type { Entry } from "../lib/types";
import { ThemeProvider } from "../theme/ThemeProvider";
import { StatusBar } from "./StatusBar";

beforeEach(async () => {
  localStorage.clear();
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

function entry(overrides: Partial<Entry>): Entry {
  return {
    path: "a.bin",
    size: 10,
    compressed: 5,
    mtime: null,
    mtime_kind: "unix",
    is_dir: false,
    encrypted: false,
    ...overrides,
  };
}

it("sums only known sizes", () => {
  render(
    <ThemeProvider>
      <StatusBar
        entries={[
          entry({ path: "a.bin", size: 10 }),
          entry({ path: "b.bin", size: null, compressed: 3 }),
          entry({ path: "dir", size: 999, is_dir: true }),
        ]}
      />
    </ThemeProvider>,
  );

  // 目录被跳过，未知大小的条目被跳过：合计只剩 a.bin 的 10 B。
  expect(screen.getByRole("status")).toHaveTextContent("10 B total");
});

it("shows a dash when every non-directory size is unknown", () => {
  render(
    <ThemeProvider>
      <StatusBar
        entries={[
          entry({ path: "stream.txt", size: null, compressed: 42 }),
          entry({ path: "dir", size: null, is_dir: true }),
        ]}
      />
    </ThemeProvider>,
  );

  expect(screen.getByRole("status")).toHaveTextContent("— total");
});

it("keeps the view, theme, language and settings controls in the status bar", () => {
  render(
    <ThemeProvider>
      <StatusBar entries={[]} />
    </ThemeProvider>,
  );

  expect(screen.getByRole("button", { name: "Tree" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Browser" })).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "Follow system" }),
  ).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Light" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Dark" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();
});
