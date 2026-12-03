import { describe, expect, it } from "vitest";

import { passwordRetryKind } from "./errors";
import type { ArchiveErrorDto } from "./types";

function dto(kind: string): ArchiveErrorDto {
  return { kind, entry: null };
}

describe("passwordRetryKind", () => {
  it("offers a password retry only for the password classes", () => {
    expect(passwordRetryKind(dto("PasswordRequired"))).toBe("PasswordRequired");
    expect(passwordRetryKind(dto("WrongPassword"))).toBe("WrongPassword");
  });

  it("never offers a password retry for corruption or other failures", () => {
    for (const kind of [
      "Corrupt",
      "Unsupported",
      "UnsafePath",
      "Io",
      "Cancelled",
      "LimitExceeded",
    ]) {
      expect(passwordRetryKind(dto(kind))).toBeNull();
    }
  });
});
