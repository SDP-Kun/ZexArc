import { useMemo } from "react";

import i18n, { useT } from "../i18n";
import { formatBytes } from "../lib/format";
import type { Entry } from "../lib/types";

export function StatusBar({ entries }: { entries: Entry[] }) {
  const t = useT();
  const locale = i18n.language || "en";

  const totals = useMemo(() => {
    let size = 0;
    let compressed = 0;
    let hasCompressed = false;

    for (const entry of entries) {
      if (entry.is_dir) {
        continue;
      }

      size += entry.size;
      if (entry.compressed !== null) {
        compressed += entry.compressed;
        hasCompressed = true;
      }
    }

    return { size, compressed, hasCompressed };
  }, [entries]);

  return (
    <footer className="zx-statusbar" role="status" aria-live="polite">
      <span className="zx-statusbar__count">
        {t("archive.entries", { count: entries.length })}
      </span>
      <span className="zx-statusbar__sep" aria-hidden="true">
        ·
      </span>
      <span>
        {t("archive.totalSize", { size: formatBytes(totals.size, locale) })}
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
    </footer>
  );
}
