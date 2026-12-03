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

it("both locales document the filename-encoding boundary hint", () => {
  for (const locale of [en, zh]) {
    const hint = (locale as Record<string, any>).encoding?.hint;
    expect(typeof hint).toBe("string");
    // 边界必须说清三件事：zip/tar/rar 与 TAR 链是真修复、7z 与单文件
    // 压缩流只是猜测、唯一的验证方式是看结果换编码。
    expect(hint).toContain("ZIP");
    expect(hint).toContain("7z");
    expect(hint).toContain("TAR");
    expect(hint).toContain("RAR");
  }

  expect((en as Record<string, any>).encoding.hint).toContain(
    "another encoding",
  );
  expect((zh as Record<string, any>).encoding.hint).toContain("再试");
});

it("the boundary hint classifies tar chains as real repair in both locales", () => {
  const enHint = (en as Record<string, any>).encoding.hint as string;
  const zhHint = (zh as Record<string, any>).encoding.hint as string;

  // tar.gz 这类 TAR 链与 ZIP/TAR/RAR 一样重解码原始名字节，属「真修复」侧；
  // 「只靠猜」侧只能是 7z 与单文件压缩流。
  expect(enHint).toContain("TAR chains");
  expect(enHint).toContain("single-file compressed streams");
  expect(zhHint).toContain("TAR 链");
  expect(zhHint).toContain("单文件压缩流");
});

it("the boundary hint states the precondition and serves both clauses", () => {
  const enHint = (en as Record<string, any>).encoding.hint as string;
  const zhHint = (zh as Record<string, any>).encoding.hint as string;

  // 「真修复」的前提是选对编码，不能只在中文里说。
  expect(enHint).toContain("right encoding");
  expect(zhHint).toContain("选对编码");
  // 收尾句要服务两个子句，而不是只挂在 7z 一句上。
  expect(enHint).toContain("Either way");
  expect(zhHint).toContain("无论哪种格式");
});
