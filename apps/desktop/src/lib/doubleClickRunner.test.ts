import { describe, expect, it, vi } from "vitest";

import {
  createDefaultDoubleClick,
  type DoubleClickSettings,
} from "./doubleClick";
import {
  confirmAsk,
  runDoubleClick,
  type AskRequest,
  type DoubleClickDeps,
} from "./doubleClickRunner";

const ARCHIVE = "C:\\archives\\bundle.tar.gz";

function settingsWith(patch: Partial<DoubleClickSettings> = {}): DoubleClickSettings {
  return { ...createDefaultDoubleClick(), ...patch };
}

function makeDeps(overrides: Partial<DoubleClickDeps> = {}): DoubleClickDeps {
  return {
    openArchive: vi.fn().mockResolvedValue(undefined),
    extractTo: vi.fn().mockResolvedValue(undefined),
    status: vi.fn().mockReturnValue("ready"),
    onAsk: vi.fn(),
    ...overrides,
  };
}

describe("runDoubleClick", () => {
  it("opens the archive for the open action", async () => {
    const deps = makeDeps();

    await runDoubleClick(deps, settingsWith(), ARCHIVE);

    expect(deps.openArchive).toHaveBeenCalledWith(ARCHIVE);
    expect(deps.extractTo).not.toHaveBeenCalled();
    expect(deps.onAsk).not.toHaveBeenCalled();
  });

  it("opens with the encoding override then extracts to the archive directory", async () => {
    const deps = makeDeps();
    const settings = settingsWith({
      defaultAction: "extract_here",
      params: { ...createDefaultDoubleClick().params, encoding: "gbk" },
    });

    await runDoubleClick(deps, settings, ARCHIVE);

    expect(deps.openArchive).toHaveBeenCalledWith(ARCHIVE, undefined, "gbk");
    expect(deps.extractTo).toHaveBeenCalledWith("C:\\archives", {
      conflict: "overwrite",
      openFolderAfter: true,
    });
  });

  it("passes auto explicitly so the settings default encoding does not leak in", async () => {
    const deps = makeDeps();
    const settings = settingsWith({ defaultAction: "extract_here" });

    await runDoubleClick(deps, settings, ARCHIVE);

    // 省略第三参在 store 里等于「用设置页的 defaultEncoding」，与双击参数
    // 里 auto = 自动探测的语义不同，因此 auto 也必须显式传下去。
    expect(deps.openArchive).toHaveBeenCalledWith(ARCHIVE, undefined, "auto");
  });

  it("extracts into a subfolder named after the archive", async () => {
    const deps = makeDeps();
    const settings = settingsWith({ defaultAction: "extract_to_folder" });

    await runDoubleClick(deps, settings, ARCHIVE);

    expect(deps.extractTo).toHaveBeenCalledWith("C:\\archives\\bundle", {
      conflict: "overwrite",
      openFolderAfter: true,
    });
  });

  it("stops before extracting when the archive could not be opened", async () => {
    const deps = makeDeps({ status: vi.fn().mockReturnValue("error") });
    const settings = settingsWith({ defaultAction: "extract_here" });

    await runDoubleClick(deps, settings, ARCHIVE);

    expect(deps.extractTo).not.toHaveBeenCalled();
  });

  it("asks without extracting for the ask action", async () => {
    const deps = makeDeps();
    const settings = settingsWith({ defaultAction: "ask" });

    await runDoubleClick(deps, settings, ARCHIVE);

    expect(deps.onAsk).toHaveBeenCalledWith({
      archivePath: ARCHIVE,
      dest: "C:\\archives",
      conflict: "overwrite",
      encoding: "auto",
      openFolderAfter: true,
    });
    expect(deps.openArchive).not.toHaveBeenCalled();
    expect(deps.extractTo).not.toHaveBeenCalled();
  });

  it("does nothing for the none action", async () => {
    const deps = makeDeps();
    const settings = settingsWith({ defaultAction: "none" });

    await runDoubleClick(deps, settings, ARCHIVE);

    expect(deps.openArchive).not.toHaveBeenCalled();
    expect(deps.extractTo).not.toHaveBeenCalled();
    expect(deps.onAsk).not.toHaveBeenCalled();
  });
});

describe("confirmAsk", () => {
  const REQUEST: AskRequest = {
    archivePath: ARCHIVE,
    dest: "C:\\archives",
    conflict: "overwrite",
    encoding: "auto",
    openFolderAfter: true,
  };

  it("reopens with the chosen encoding then extracts with the chosen options", async () => {
    const deps = makeDeps();

    await confirmAsk(deps, REQUEST, "skip", "gbk", false);

    expect(deps.openArchive).toHaveBeenCalledWith(ARCHIVE, undefined, "gbk");
    expect(deps.extractTo).toHaveBeenCalledWith("C:\\archives", {
      conflict: "skip",
      openFolderAfter: false,
    });
  });

  it("does not extract when reopening fails", async () => {
    const deps = makeDeps({ status: vi.fn().mockReturnValue("error") });

    await confirmAsk(deps, REQUEST, "overwrite", "auto", true);

    expect(deps.extractTo).not.toHaveBeenCalled();
  });
});
