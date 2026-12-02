import { expect, it } from "vitest";

import zh from "./locales/zh-CN.json";
import en from "./locales/en.json";

function flatten(obj: any, prefix = ""): string[] {
  return Object.entries(obj).flatMap(([k, v]) =>
    typeof v === "object" ? flatten(v, `${prefix}${k}.`) : [`${prefix}${k}`],
  );
}

it("en has exactly the same keys as zh-CN", () => {
  expect(flatten(en).sort()).toEqual(flatten(zh).sort());
});
