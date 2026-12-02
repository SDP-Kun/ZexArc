import { describe, expect, it } from "vitest";

import { resolveBootstrapTheme } from "./bootstrap";

function storage(values: Record<string, string>): {
  getItem(key: string): string | null;
} {
  return {
    getItem: (key) => values[key] ?? null,
  };
}

describe("resolveBootstrapTheme", () => {
  it("reads the theme from zx.settings first", () => {
    expect(
      resolveBootstrapTheme(
        storage({ "zx.settings": JSON.stringify({ theme: "dark" }) }),
        false,
      ),
    ).toBe("dark");
    expect(
      resolveBootstrapTheme(
        storage({ "zx.settings": JSON.stringify({ theme: "light" }) }),
        true,
      ),
    ).toBe("light");
  });

  it("resolves system from zx.settings", () => {
    expect(
      resolveBootstrapTheme(
        storage({ "zx.settings": JSON.stringify({ theme: "system" }) }),
        true,
      ),
    ).toBe("dark");
  });

  it("falls back to zx.theme when settings are absent or invalid", () => {
    expect(
      resolveBootstrapTheme(storage({ "zx.theme": "light" }), true),
    ).toBe("light");
    expect(
      resolveBootstrapTheme(
        storage({
          "zx.settings": "{broken",
          "zx.theme": "dark",
        }),
        false,
      ),
    ).toBe("dark");
  });

  it("falls back to the system when neither key is usable", () => {
    expect(resolveBootstrapTheme(storage({}), true)).toBe("dark");
    expect(resolveBootstrapTheme(storage({}), false)).toBe("light");
    expect(
      resolveBootstrapTheme(
        storage({ "zx.settings": JSON.stringify({ theme: "neon" }) }),
        true,
      ),
    ).toBe("dark");
  });

  it("survives storage access failures", () => {
    const throwing = {
      getItem: () => {
        throw new Error("storage unavailable");
      },
    };

    expect(resolveBootstrapTheme(throwing, false)).toBe("light");
    expect(resolveBootstrapTheme(null, true)).toBe("dark");
  });
});
