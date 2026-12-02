import { useT } from "../i18n";
import type { ArchiveErrorDto } from "../lib/types";

interface ErrorToastProps {
  /** 命令层错误；只用 `kind` 查本地化文案。 */
  error: ArchiveErrorDto;
  onDismiss: () => void;
}

/**
 * 轻量错误提示。
 *
 * 用于没有专属对话框承载错误的动作（例如直接打开普通条目失败）；
 * `role="alert"` 让屏幕阅读器立即播报。
 */
export function ErrorToast({ error, onDismiss }: ErrorToastProps) {
  const t = useT();

  return (
    <div className="zx-toast" role="alert">
      <span className="zx-toast__message">{t(`errors.${error.kind}`)}</span>
      <button type="button" className="zx-button zx-toast__close" onClick={onDismiss}>
        {t("common.close")}
      </button>
    </div>
  );
}
