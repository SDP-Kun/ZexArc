import { useT } from "../i18n";
import type { ArchiveErrorDto } from "../lib/types";
import { useFocusTrap } from "./useFocusTrap";

interface OpenExecutableDialogProps {
  /** 打开该条目的归档文件名，用于把确认绑定到具体归档。 */
  archiveName: string;
  /** 归档内完整路径；原样展示，不做截断。 */
  entryPath: string;
  /** 上一次尝试失败的错误；`null` 表示没有错误。 */
  error?: ArchiveErrorDto | null;
  /** 解压 / 打开命令是否在途；期间三个选项都不可再次触发。 */
  busy?: boolean;
  onRunInTemp: () => void;
  onRunInFolder: () => void;
  onCancel: () => void;
}

/**
 * 可执行条目的运行确认框。
 *
 * 三个选项与文案在 Wave B brief 中固定：临时目录运行、指定目录运行、取消。
 * 未点前两个按钮时，上层不会发出任何解压 / 运行命令。
 */
export function OpenExecutableDialog({
  archiveName,
  entryPath,
  error = null,
  busy = false,
  onRunInTemp,
  onRunInFolder,
  onCancel,
}: OpenExecutableDialogProps) {
  const t = useT();
  const containerRef = useFocusTrap();

  return (
    <div className="zx-modal" role="presentation">
      <section
        ref={containerRef}
        className="zx-dialog zx-dialog--wide"
        role="dialog"
        aria-modal="true"
        aria-labelledby="zx-open-executable-title"
        aria-describedby="zx-open-executable-warning"
        aria-busy={busy}
      >
        <header className="zx-dialog__header">
          <h2 className="zx-dialog__title" id="zx-open-executable-title">
            {t("openFile.title")}
          </h2>
          <p className="zx-dialog__file" title={archiveName}>
            {archiveName}
          </p>
        </header>

        <p className="zx-dialog__label">{t("openFile.pathLabel")}</p>
        <p className="zx-dialog__path" title={entryPath}>
          {entryPath}
        </p>

        <p className="zx-dialog__warning" id="zx-open-executable-warning">
          {t("openFile.warning")}
        </p>

        {error !== null && (
          <p className="zx-dialog__error" role="alert">
            {t(`errors.${error.kind}`)}
          </p>
        )}

        {busy && (
          <p className="zx-dialog__status" role="status">
            {t("openFile.working")}
          </p>
        )}

        <footer className="zx-dialog__actions zx-dialog__actions--stacked">
          <button
            type="button"
            className="zx-button zx-button--primary"
            disabled={busy}
            onClick={onRunInTemp}
          >
            {t("openFile.runInTemp")}
          </button>
          <button
            type="button"
            className="zx-button"
            disabled={busy}
            onClick={onRunInFolder}
          >
            {t("openFile.runInFolder")}
          </button>
          <button
            type="button"
            className="zx-button"
            disabled={busy}
            autoFocus
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
        </footer>
      </section>
    </div>
  );
}
