import { useMemo } from "react";

import type { ViewMode } from "../lib/viewMode";
import { EncodingSwitcher } from "./EncodingSwitcher";
import i18n, { useT } from "../i18n";
import { formatBytes } from "../lib/format";
import type { Entry } from "../lib/types";
import { PreferenceControls } from "./PreferenceControls";

export function StatusBar({
  entries,
  viewMode,
  onViewModeChange,
  onOpenSettings,
}: {
  entries: Entry[];
  /** 当前目录视图模式；偏好控件在状态栏右侧。 */
  viewMode?: ViewMode;
  onViewModeChange?: (mode: ViewMode) => void;
  onOpenSettings?: () => void;
}) {
  const t = useT();
  const locale = i18n.language || "en";

  const totals = useMemo(() => {
    let size = 0;
    let hasSize = false;
    let compressed = 0;
    let hasCompressed = false;

    for (const entry of entries) {
      if (entry.is_dir) {
        continue;
      }

      // 只累加已知大小；全部未知时合计显示破折号，而不是误导性的 0 B。
      if (entry.size !== null) {
        size += entry.size;
        hasSize = true;
      }
      if (entry.compressed !== null) {
        compressed += entry.compressed;
        hasCompressed = true;
      }
    }

    return { size, hasSize, compressed, hasCompressed };
  }, [entries]);

  return (
    <footer className="zx-statusbar">
      <div className="zx-statusbar__info" role="status" aria-live="polite">
        <span className="zx-statusbar__count">
          {t("archive.entries", { count: entries.length })}
        </span>
        <span className="zx-statusbar__sep" aria-hidden="true">
          ·
        </span>
        <span>
          {t("archive.totalSize", {
            size: formatBytes(totals.hasSize ? totals.size : null, locale),
          })}
        </span>
        {totals.hasCompressed && (
          <>
            <span className="zx-statusbar__sep" aria-hidden="true">
              ·
            </span>
            <span>
              {t("archive.totalCompressed", {
                size: formatBytes(totals.compressed, locale),
              })}
            </span>
          </>
        )}
      </div>
      <PreferenceControls
        viewMode={viewMode}
        onViewModeChange={onViewModeChange}
        onOpenSettings={onOpenSettings}
      />
      <EncodingSwitcher />
    </footer>
  );
}
