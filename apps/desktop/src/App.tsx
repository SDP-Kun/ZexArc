import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { ArchiveView } from "./components/ArchiveView";
import { DoubleClickDialog } from "./components/DoubleClickDialog";
import { EmptyState } from "./components/EmptyState";
import { ErrorToast } from "./components/ErrorToast";
import { OpenExecutableDialog } from "./components/OpenExecutableDialog";
import { PasswordDialog } from "./components/PasswordDialog";
import { ProgressDialog } from "./components/ProgressDialog";
import { SettingsView } from "./components/SettingsView";
import { StatusBar } from "./components/StatusBar";
import { TitleBar } from "./components/TitleBar";
import { Toolbar } from "./components/Toolbar";
import { useT } from "./i18n";
import {
  firstSupportedArchivePath,
  onDragDrop,
  onOpenRequest,
  openEntry,
  openEntryIn,
  openPath,
  pickArchive,
  pickDirectory,
  takeStartupPath,
  toArchiveErrorDto,
} from "./lib/commands";
import {
  confirmAsk,
  runDoubleClick,
  type AskRequest,
  type DoubleClickDeps,
} from "./lib/doubleClickRunner";
import { passwordRetryKind, type PasswordRetryKind } from "./lib/errors";
import { encodingSlug, type EncodingSetting } from "./lib/encoding";
import { isExecutableEntryPath } from "./lib/openEntry";
import type { ConflictSetting } from "./lib/settings";
import { extractionSelection } from "./lib/tree";
import type { ArchiveErrorDto, Entry } from "./lib/types";
import { useArchiveStore } from "./store/useArchiveStore";
import { useSettingsStore } from "./store/useSettingsStore";
import "./styles/app.css";

/** 取归档文件名，作为树根与面包屑的第一段。 */
function baseName(path: string | null): string {
  if (path === null) {
    return "";
  }

  const normalized = path.replace(/[\\/]+$/, "");
  const index = Math.max(
    normalized.lastIndexOf("/"),
    normalized.lastIndexOf("\\"),
  );

  return index >= 0 ? normalized.slice(index + 1) : normalized;
}

/** 加密条目打开失败后的密码重试请求；`retry` 带密码重放失败的命令。 */
interface EntryPasswordPrompt {
  error: PasswordRetryKind;
  /** 归档文件名，仅用于展示。 */
  archiveName: string;
  /** 重放命令是否在途（`PasswordDialog` 据此禁用输入与提交）。 */
  busy: boolean;
  retry: (password: string) => Promise<void>;
}

/**
 * 调用 `open_entry`；未提供密码时不携带该参数（省略即未提供），
 * `undefined` 不混入命令调用的参数列表。`encoding` 是文件名编码覆盖 slug，
 * `"auto"` 与缺省等价：Auto 保持原有调用形状，覆盖时才带上它，
 * 让条目查找与列表用同一套解码结果。
 */
function openEntryWith(
  archive: string,
  entryPath: string,
  allowExecute: boolean,
  password?: string,
  encoding?: string,
): Promise<void> {
  if (encoding !== undefined && encoding !== "auto") {
    return password === undefined
      ? openEntry(archive, entryPath, allowExecute, undefined, encoding)
      : openEntry(archive, entryPath, allowExecute, password, encoding);
  }
  return password === undefined
    ? openEntry(archive, entryPath, allowExecute)
    : openEntry(archive, entryPath, allowExecute, password);
}

/**
 * 调用 `open_entry_in`；未提供密码时不携带该参数（省略即未提供），
 * `undefined` 不混入命令调用的参数列表。`encoding` 语义同 [`openEntryWith`]。
 */
function openEntryInWith(
  archive: string,
  entryPath: string,
  dest: string,
  password?: string,
  encoding?: string,
): Promise<string> {
  if (encoding !== undefined && encoding !== "auto") {
    return password === undefined
      ? openEntryIn(archive, entryPath, dest, undefined, encoding)
      : openEntryIn(archive, entryPath, dest, password, encoding);
  }
  return password === undefined
    ? openEntryIn(archive, entryPath, dest)
    : openEntryIn(archive, entryPath, dest, password);
}

export default function App() {
  const t = useT();
  const entries = useArchiveStore((state) => state.entries);
  const status = useArchiveStore((state) => state.status);
  const error = useArchiveStore((state) => state.error);
  const archivePath = useArchiveStore((state) => state.archivePath);
  const failedOpenPath = useArchiveStore((state) => state.failedOpenPath);
  const viewMode = useArchiveStore((state) => state.viewMode);
  const currentDir = useArchiveStore((state) => state.currentDir);
  const encodingHint = useArchiveStore((state) => state.encodingHint);
  const openArchive = useArchiveStore((state) => state.openArchive);
  const extractTo = useArchiveStore((state) => state.extractTo);
  const extractSelected = useArchiveStore((state) => state.extractSelected);
  const cancel = useArchiveStore((state) => state.cancel);
  const dismissPasswordPrompt = useArchiveStore(
    (state) => state.dismissPasswordPrompt,
  );
  const setViewMode = useArchiveStore((state) => state.setViewMode);
  const setCurrentDir = useArchiveStore((state) => state.setCurrentDir);

  /** 等待用户确认的可执行条目；`null` 表示没有待确认的条目。 */
  const [pendingExecutable, setPendingExecutable] = useState<{
    entry: Entry;
    archivePath: string;
    archiveName: string;
    error: ArchiveErrorDto | null;
    busy: boolean;
  } | null>(null);
  /** 非可执行条目打开失败时显示的错误 toast。 */
  const [openError, setOpenError] = useState<ArchiveErrorDto | null>(null);
  /** 加密条目打开失败后的密码重试请求；`null` 表示没有待输入的密码。 */
  const [entryPasswordPrompt, setEntryPasswordPrompt] =
    useState<EntryPasswordPrompt | null>(null);
  /** 可执行条目的解压 / 打开命令是否在途（即使对话框因换包被清掉也保留）。 */
  const [executableBusy, setExecutableBusy] = useState(false);
  /** 同步守卫：状态更新前的重复点击也不能再次发命令。 */
  const openingExecutableRef = useRef(false);
  /** 非可执行条目打开 / 密码重放命令的同步守卫（同 `openingExecutableRef`）。 */
  const openingEntryRef = useRef(false);
  /** 当前整页视图；设置页替换工具栏与文件区。 */
  const [view, setView] = useState<"archive" | "settings">("archive");
  /** 「先询问」动作待确认的解压请求；`null` 表示没有待确认的解压。 */
  const [askRequest, setAskRequest] = useState<AskRequest | null>(null);
  /** 同步守卫：双击执行中不接受第二个请求。 */
  const doubleClickRef = useRef(false);
  /**
   * 首个实例的启动路径请求；同一组件生命周期内只发一次。
   *
   * `takeStartupPath` 是取走即清空，而 StrictMode 会把 effect 卸载再挂载
   * 一遍：若两轮各发一次，第一轮取到的路径会随 cleanup 丢弃，第二轮只能
   * 拿到 null。把 promise 留在 ref 里，两轮共享同一结果。
   */
  const startupPathRef = useRef<Promise<string | null> | null>(null);

  const hasArchive =
    status === "ready" || status === "extracting" || status === "cancelling";
  const busy =
    status === "loading" ||
    status === "extracting" ||
    status === "cancelling";
  const archiveName = useMemo(() => baseName(archivePath), [archivePath]);

  // 归档切换 / 开始打开新归档时，旧归档的待确认条目与错误提示必须立即失效。
  useEffect(() => {
    setPendingExecutable(null);
    setOpenError(null);
    setEntryPasswordPrompt(null);
    // 询问框绑定的目标与归档名来自旧归档，换包后继续挂着会误导用户。
    setAskRequest(null);
  }, [archivePath]);

  // 拖入窗口的 .zip / .tar 直接打开；其他文件忽略。
  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;

    void onDragDrop((event) => {
      const path = firstSupportedArchivePath(event.paths);
      if (path !== null) {
        void openArchive(path);
      }
    })
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          unlisten = stop;
        }
      })
      .catch((listenerError: unknown) => {
        console.error("zex-arch: drag-drop listener failed", listenerError);
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [openArchive]);

  const handleOpen = async () => {
    try {
      const path = await pickArchive(
        t("archive.openTitle"),
        t("archive.filterArchives"),
      );
      if (path !== null) {
        await openArchive(path);
      }
    } catch (dialogError) {
      console.error("zex-arch: open dialog failed", dialogError);
    }
  };

  const handleExtract = async () => {
    if (!hasArchive) {
      return;
    }

    try {
      const dest = await pickDirectory(t("progress.chooseDestination"));
      if (dest !== null) {
        await extractTo(dest);
      }
    } catch (dialogError) {
      console.error("zex-arch: destination dialog failed", dialogError);
    }
  };

  const handleExtractEntry = async (entry: Entry) => {
    if (!hasArchive || busy) {
      return;
    }

    try {
      const dest = await pickDirectory(t("progress.chooseDestination"));
      if (dest !== null) {
        await extractSelected([extractionSelection(entry)], dest);
      }
    } catch (dialogError) {
      console.error("zex-arch: destination dialog failed", dialogError);
    }
  };

  /**
   * 按当前设置执行一次双击动作。
   *
   * 设置用 `getState()` 现取，订阅不必因为改设置而重建；同步守卫挡住
   * 状态更新前的重复事件。
   */
  const handleDoubleClickPath = useCallback(
    (path: string) => {
      if (doubleClickRef.current) {
        return;
      }
      doubleClickRef.current = true;
      const deps: DoubleClickDeps = {
        openArchive,
        extractTo,
        status: () => useArchiveStore.getState().status,
        onAsk: (request) => setAskRequest(request),
      };
      void runDoubleClick(deps, useSettingsStore.getState().doubleClick, path)
        .catch((actionError: unknown) => {
          console.error("zex-arch: double-click action failed", actionError);
        })
        .finally(() => {
          doubleClickRef.current = false;
        });
    },
    [openArchive, extractTo],
  );

  // 首个实例的启动归档与第二实例转发的归档都走同一个处理器。
  useEffect(() => {
    let disposed = false;
    let stopRequest: (() => void) | undefined;

    // 取用 promise 只发一次：StrictMode 的第二轮 effect 复用它，不会因为
    // 第一轮被 cleanup 丢掉结果而拿到空的槽。
    if (startupPathRef.current === null) {
      startupPathRef.current = takeStartupPath();
    }

    void startupPathRef.current
      .then((path) => {
        if (!disposed && path !== null) {
          handleDoubleClickPath(path);
        }
      })
      .catch((startupError: unknown) => {
        console.error("zex-arch: startup path failed", startupError);
      });

    void onOpenRequest((path) => {
      if (!disposed) {
        handleDoubleClickPath(path);
      }
    })
      .then((stop) => {
        if (disposed) {
          stop();
        } else {
          stopRequest = stop;
        }
      })
      .catch((listenerError: unknown) => {
        console.error("zex-arch: open-request listener failed", listenerError);
      });

    return () => {
      disposed = true;
      stopRequest?.();
    };
  }, [handleDoubleClickPath]);

  /** 询问框确认：关掉询问框，用选定参数解压；进度由 `ProgressDialog` 接管。 */
  const confirmDoubleClickAsk = (
    conflict: ConflictSetting,
    encoding: EncodingSetting,
    openFolderAfter: boolean,
  ) => {
    if (askRequest === null) {
      return;
    }
    const request = askRequest;
    setAskRequest(null);
    void confirmAsk(
      {
        openArchive,
        extractTo,
        status: () => useArchiveStore.getState().status,
        onAsk: () => undefined,
      },
      request,
      conflict,
      encoding,
      openFolderAfter,
    ).catch((actionError: unknown) => {
      console.error("zex-arch: double-click extraction failed", actionError);
    });
  };

  /** 解压到缓存临时目录并用系统默认程序打开；密码类失败转入密码提示。 */
  const runInTemp = async (password?: string) => {
    if (pendingExecutable === null || openingExecutableRef.current) {
      return;
    }

    openingExecutableRef.current = true;
    setExecutableBusy(true);
    setEntryPasswordPrompt((current) =>
      current === null ? null : { ...current, busy: true },
    );
    setPendingExecutable((current) =>
      current === null ? null : { ...current, error: null, busy: true },
    );
    try {
      await openEntryWith(
        pendingExecutable.archivePath,
        pendingExecutable.entry.path,
        true,
        password,
        encodingSlug(encodingHint),
      );
      setPendingExecutable(null);
      setEntryPasswordPrompt(null);
    } catch (openError) {
      const dto = toArchiveErrorDto(openError);
      const retryable = passwordRetryKind(dto);
      if (retryable !== null) {
        setEntryPasswordPrompt({
          error: retryable,
          archiveName: baseName(pendingExecutable.archivePath),
          busy: false,
          retry: (next) => runInTemp(next),
        });
      }
      setPendingExecutable((current) =>
        current === null
          ? null
          : {
              ...current,
              busy: false,
              error: retryable === null ? dto : null,
            },
      );
    } finally {
      openingExecutableRef.current = false;
      setExecutableBusy(false);
      setEntryPasswordPrompt((current) =>
        current === null ? null : { ...current, busy: false },
      );
    }
  };

  /** 选择目录、解压到该目录，再打开落盘文件。 */
  const runInFolder = async () => {
    if (pendingExecutable === null || openingExecutableRef.current) {
      return;
    }

    openingExecutableRef.current = true;
    setExecutableBusy(true);
    setPendingExecutable((current) =>
      current === null ? null : { ...current, error: null, busy: true },
    );
    try {
      const dest = await pickDirectory(t("progress.chooseDestination"));
      if (dest === null) {
        setPendingExecutable((current) =>
          current === null ? null : { ...current, busy: false },
        );
        return;
      }
      await openExecutableIn(dest);
    } catch (openError) {
      setPendingExecutable((current) =>
        current === null
          ? null
          : {
              ...current,
              busy: false,
              error: toArchiveErrorDto(openError),
            },
      );
    } finally {
      openingExecutableRef.current = false;
      setExecutableBusy(false);
    }
  };

  /**
   * 解压单条到 `dest` 并打开落盘文件；密码类失败转入密码提示，重试时
   * 只重放解压命令（不再询问目录）。
   */
  const openExecutableIn = async (dest: string, password?: string) => {
    if (pendingExecutable === null) {
      return;
    }
    try {
      const path = await openEntryInWith(
        pendingExecutable.archivePath,
        pendingExecutable.entry.path,
        dest,
        password,
        encodingSlug(encodingHint),
      );
      await openPath(path);
      setPendingExecutable(null);
      setEntryPasswordPrompt(null);
    } catch (openError) {
      const dto = toArchiveErrorDto(openError);
      const retryable = passwordRetryKind(dto);
      if (retryable !== null) {
        setEntryPasswordPrompt({
          error: retryable,
          archiveName: baseName(pendingExecutable.archivePath),
          busy: false,
          retry: (next) => replayOpenIn(dest, next),
        });
      }
      setPendingExecutable((current) =>
        current === null
          ? null
          : {
              ...current,
              busy: false,
              error: retryable === null ? dto : null,
            },
      );
    }
  };

  /**
   * 密码重试重放 `openExecutableIn`；这条路径没有 `runInFolder` 的外层
   * 在途守卫，这里自行加锁并置 busy，防止重复提交发出重复命令。
   */
  const replayOpenIn = async (dest: string, password?: string) => {
    if (pendingExecutable === null || openingExecutableRef.current) {
      return;
    }

    openingExecutableRef.current = true;
    setExecutableBusy(true);
    setEntryPasswordPrompt((current) =>
      current === null ? null : { ...current, busy: true },
    );
    try {
      await openExecutableIn(dest, password);
    } finally {
      openingExecutableRef.current = false;
      setExecutableBusy(false);
      setEntryPasswordPrompt((current) =>
        current === null ? null : { ...current, busy: false },
      );
    }
  };

  const cancelExecutable = () => {
    if (openingExecutableRef.current) {
      return;
    }
    setPendingExecutable(null);
  };

  /** 打开非可执行条目；密码类失败转入密码提示，重试带密码重放。 */
  const openPlainEntry = async (entry: Entry, password?: string) => {
    if (archivePath === null || openingEntryRef.current) {
      return;
    }

    // 同步守卫：状态更新前的重复点击也不能再次发命令。
    openingEntryRef.current = true;
    setEntryPasswordPrompt((current) =>
      current === null ? null : { ...current, busy: true },
    );
    try {
      await openEntryWith(archivePath, entry.path, false, password, encodingSlug(encodingHint));
      setOpenError(null);
      setEntryPasswordPrompt(null);
    } catch (openError) {
      const dto = toArchiveErrorDto(openError);
      const retryable = passwordRetryKind(dto);
      if (retryable !== null) {
        setEntryPasswordPrompt({
          error: retryable,
          archiveName: baseName(archivePath),
          busy: false,
          retry: (next) => openPlainEntry(entry, next),
        });
        return;
      }
      console.error("zex-arch: failed to open entry", entry.path, dto);
      setEntryPasswordPrompt(null);
      setOpenError(dto);
    } finally {
      openingEntryRef.current = false;
      setEntryPasswordPrompt((current) =>
        current === null ? null : { ...current, busy: false },
      );
    }
  };

  const handleOpenEntry = (entry: Entry) => {
    if (!hasArchive || busy || archivePath === null) {
      return;
    }

    if (isExecutableEntryPath(entry.path)) {
      setPendingExecutable({
        entry,
        archivePath,
        archiveName: baseName(archivePath),
        error: null,
        busy: false,
      });
      return;
    }

    void openPlainEntry(entry);
  };

  return (
    <div className="app-shell zx-app">
      <TitleBar
        archivePath={archivePath}
        running={
          status === "extracting" ||
          status === "cancelling" ||
          pendingExecutable?.busy === true ||
          executableBusy
        }
        onCancelRunning={cancel}
      />
      {view === "settings" ? (
        <SettingsView onBack={() => setView("archive")} />
      ) : (
        <>
          <Toolbar
            canOpen={!busy}
            canExtract={hasArchive && entries.length > 0 && !busy}
            viewMode={viewMode}
            onOpen={() => void handleOpen()}
            onExtract={() => void handleExtract()}
            onViewModeChange={setViewMode}
            onOpenSettings={() => setView("settings")}
          />
          <main className="zx-main">
            {hasArchive ? (
              <ArchiveView
                entries={entries}
                archiveName={archiveName}
                viewMode={viewMode}
                currentDir={currentDir}
                onNavigate={setCurrentDir}
                onOpenEntry={handleOpenEntry}
                onExtractEntry={(entry) => void handleExtractEntry(entry)}
              />
            ) : (
              <EmptyState
                busy={status === "loading"}
                error={error === null ? null : t(`errors.${error.kind}`)}
              />
            )}
          </main>
          <StatusBar entries={entries} />
        </>
      )}
      <ProgressDialog />
      {failedOpenPath !== null && (
        <PasswordDialog
          archiveName={baseName(failedOpenPath)}
          error={
            error?.kind === "WrongPassword" ? "WrongPassword" : "PasswordRequired"
          }
          busy={status === "loading"}
          onSubmit={(password) => {
            // 带上当前编码覆盖重试：切换编码后重开头加密归档时，
            // 用户输入的密码不能把覆盖丢回设置默认值。
            void openArchive(failedOpenPath, password, encodingHint);
          }}
          onCancel={dismissPasswordPrompt}
        />
      )}
      {pendingExecutable !== null && entryPasswordPrompt === null && (
        <OpenExecutableDialog
          archiveName={pendingExecutable.archiveName}
          entryPath={pendingExecutable.entry.path}
          error={pendingExecutable.error}
          busy={pendingExecutable.busy}
          onRunInTemp={() => void runInTemp()}
          onRunInFolder={() => void runInFolder()}
          onCancel={cancelExecutable}
        />
      )}
      {entryPasswordPrompt !== null && (
        <PasswordDialog
          archiveName={entryPasswordPrompt.archiveName}
          error={entryPasswordPrompt.error}
          scope="entry"
          busy={entryPasswordPrompt.busy}
          onSubmit={(password) => {
            void entryPasswordPrompt.retry(password);
          }}
          onCancel={() => setEntryPasswordPrompt(null)}
        />
      )}
      {askRequest !== null && (
        <DoubleClickDialog
          request={askRequest}
          onConfirm={confirmDoubleClickAsk}
          onCancel={() => setAskRequest(null)}
        />
      )}
      {openError !== null && (
        <ErrorToast
          error={openError}
          onDismiss={() => setOpenError(null)}
        />
      )}
    </div>
  );
}
