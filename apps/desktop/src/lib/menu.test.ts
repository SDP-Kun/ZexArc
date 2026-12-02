import { describe, expect, it } from "vitest";

import { fitMenuPosition } from "./menu";

describe("fitMenuPosition", () => {
  it("keeps the cursor position when the menu fits", () => {
    expect(fitMenuPosition(100, 80, 200, 120, 800, 600)).toEqual({
      left: 100,
      top: 80,
    });
  });

  it("flips to the left of the cursor near the right edge", () => {
    expect(fitMenuPosition(700, 80, 200, 120, 800, 600, 8)).toEqual({
      left: 500,
      top: 80,
    });
  });

  it("flips above the cursor near the bottom edge", () => {
    expect(fitMenuPosition(100, 560, 200, 120, 800, 600, 8)).toEqual({
      left: 100,
      top: 440,
    });
  });

  it("flips both axes in the bottom-right corner", () => {
    expect(fitMenuPosition(780, 590, 200, 120, 800, 600, 8)).toEqual({
      left: 580,
      top: 470,
    });
  });

  it("clamps oversized menus to the viewport margin", () => {
    expect(fitMenuPosition(10, 10, 900, 700, 800, 600, 8)).toEqual({
      left: 8,
      top: 8,
    });
  });

  it("keeps the menu inside the margin when the flipped side overflows", () => {
    expect(fitMenuPosition(705, 80, 720, 120, 800, 600, 8)).toEqual({
      left: 8,
      top: 80,
    });
  });
});
