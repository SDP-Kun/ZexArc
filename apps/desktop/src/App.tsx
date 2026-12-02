import { useEffect, useMemo } from "react";

import { ArchiveView } from "./components/ArchiveView";
import { EmptyState } from "./components/EmptyState";
import { ProgressDialog } from "./components/ProgressDialog";
import { StatusBar } from "./components/StatusBar";
import { Toolbar } from "./components/Toolbar";
import { useT } from "./i18n";
import {
  firstSupportedArchivePath,
  onDragDrop,
  pickArchive,
  pickDirectory,
} from "./lib/commands";
import type { Entry } from "./lib/types";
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
  const setViewMode = useArchiveStore((state) => state.setViewMode);
  const setCurrentDir = useArchiveStore((state) => state.setCurrentDir);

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
        await extractSelected([entry.path], dest);
      }
    } catch (dialogError) {
      console.error("zex-arch: destination dialog failed", dialogError);
    }
  };

  return (
    <div className="app-shell zx-app">
      <Toolbar
        canOpen={!busy}
        canExtract={hasArchive && entries.length > 0 && !busy}
        viewMode={viewMode}
        onOpen={() => void handleOpen()}
        onExtract={() => void handleExtract()}
        onViewModeChange={setViewMode}
      />
      <main className="zx-main">
        {hasArchive ? (
          <ArchiveView
            entries={entries}
            archiveName={archiveName}
            viewMode={viewMode}
            currentDir={currentDir}
            onNavigate={setCurrentDir}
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
      <ProgressDialog />
    </div>
  );
}
