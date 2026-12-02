import { useEffect, useMemo, useRef, useState } from "react";

import { ArchiveView } from "./components/ArchiveView";
import { EmptyState } from "./components/EmptyState";
import { OpenExecutableDialog } from "./components/OpenExecutableDialog";
import { ProgressDialog } from "./components/ProgressDialog";
import { SettingsView } from "./components/SettingsView";
import { StatusBar } from "./components/StatusBar";
import { TitleBar } from "./components/TitleBar";
import { Toolbar } from "./components/Toolbar";
import { useT } from "./i18n";
import {
  firstSupportedArchivePath,
  onDragDrop,
  openEntry,
  openEntryIn,
  openPath,
  pickArchive,
  pickDirectory,
  toArchiveErrorDto,
} from "./lib/commands";
import { isExecutableEntryPath } from "./lib/openEntry";
import { extractionSelection } from "./lib/tree";
import type { ArchiveErrorDto, Entry } from "./lib/types";
import { useArchiveStore } from "./store/useArchiveStore";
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

export default function App() {
  const t = useT();
  const entries = useArchiveStore((state) => state.entries);
  const status = useArchiveStore((state) => state.status);
  const error = useArchiveStore((state) => state.error);
  const archivePath = useArchiveStore((state) => state.archivePath);
  const viewMode = useArchiveStore((state) => state.viewMode);
  const currentDir = useArchiveStore((state) => state.currentDir);
  const openArchive = useArchiveStore((state) => state.openArchive);
  const extractTo = useArchiveStore((state) => state.extractTo);
  const extractSelected = useArchiveStore((state) => state.extractSelected);
  const cancel = useArchiveStore((state) => state.cancel);
  const setViewMode = useArchiveStore((state) => state.setViewMode);
  const setCurrentDir = useArchiveStore((state) => state.setCurrentDir);

  /** 等待用户确认的可执行条目；`null` 表示没有待确认的条目。 */
  const [pendingExecutable, setPendingExecutable] = useState<{
    entry: Entry;
    error: ArchiveErrorDto | null;
    busy: boolean;
  } | null>(null);
  /** 同步守卫：状态更新前的重复点击也不能再次发命令。 */
  const openingExecutableRef = useRef(false);
  /** 当前整页视图；设置页替换工具栏与文件区。 */
  const [view, setView] = useState<"archive" | "settings">("archive");

  const hasArchive = status === "ready" || status === "extracting";
  const busy = status === "loading" || status === "extracting";
  const archiveName = useMemo(() => baseName(archivePath), [archivePath]);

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

  /** 解压到缓存临时目录并用系统默认程序打开。 */
  const runInTemp = async () => {
    if (
      archivePath === null ||
      pendingExecutable === null ||
      openingExecutableRef.current
    ) {
      return;
    }

    openingExecutableRef.current = true;
    setPendingExecutable((current) =>
      current === null ? null : { ...current, error: null, busy: true },
    );
    try {
      await openEntry(archivePath, pendingExecutable.entry.path);
      setPendingExecutable(null);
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
    }
  };

  /** 选择目录、解压到该目录，再打开落盘文件。 */
  const runInFolder = async () => {
    if (
      archivePath === null ||
      pendingExecutable === null ||
      openingExecutableRef.current
    ) {
      return;
    }

    openingExecutableRef.current = true;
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
      const path = await openEntryIn(
        archivePath,
        pendingExecutable.entry.path,
        dest,
      );
      await openPath(path);
      setPendingExecutable(null);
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
    }
  };

  const cancelExecutable = () => {
    if (openingExecutableRef.current) {
      return;
    }
    setPendingExecutable(null);
  };

  const handleOpenEntry = (entry: Entry) => {
    if (!hasArchive || busy || archivePath === null) {
      return;
    }

    if (isExecutableEntryPath(entry.path)) {
      setPendingExecutable({ entry, error: null, busy: false });
      return;
    }

    void openEntry(archivePath, entry.path).catch((openError: unknown) => {
      // 普通文件没有确认框可承载错误；保底只写日志，避免静默吞掉。
      console.error(
        "zex-arch: failed to open entry",
        entry.path,
        toArchiveErrorDto(openError),
      );
    });
  };

  return (
    <div className="app-shell zx-app">
      <TitleBar
        archivePath={archivePath}
        running={status === "extracting"}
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
      {pendingExecutable !== null && (
        <OpenExecutableDialog
          entryPath={pendingExecutable.entry.path}
          error={pendingExecutable.error}
          busy={pendingExecutable.busy}
          onRunInTemp={() => void runInTemp()}
          onRunInFolder={() => void runInFolder()}
          onCancel={cancelExecutable}
        />
      )}
    </div>
  );
}
