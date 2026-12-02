import { useEffect } from "react";

import { EmptyState } from "./components/EmptyState";
import { FileTable } from "./components/FileTable";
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
import { useArchiveStore } from "./store/useArchiveStore";
import "./styles/app.css";

export default function App() {
  const t = useT();
  const entries = useArchiveStore((state) => state.entries);
  const status = useArchiveStore((state) => state.status);
  const error = useArchiveStore((state) => state.error);
  const openArchive = useArchiveStore((state) => state.openArchive);
  const extractTo = useArchiveStore((state) => state.extractTo);

  const hasArchive = status === "ready" || status === "extracting";
  const busy = status === "loading" || status === "extracting";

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

  return (
    <div className="app-shell zx-app">
      <Toolbar
        canOpen={!busy}
        canExtract={hasArchive && entries.length > 0 && !busy}
        onOpen={() => void handleOpen()}
        onExtract={() => void handleExtract()}
      />
      <main className="zx-main">
        {hasArchive ? (
          <FileTable entries={entries} />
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
