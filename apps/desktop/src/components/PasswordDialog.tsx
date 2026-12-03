import { useT } from "../i18n";
import { PasswordPrompt } from "./PasswordPrompt";
import { useFocusTrap } from "./useFocusTrap";

export interface PasswordDialogProps {
  /** 归档文件名，仅用于展示。 */
  archiveName?: string;
  /** 上一次尝试的错误类别；`WrongPassword` 时额外显示密码错误提示。 */
  error?: "PasswordRequired" | "WrongPassword";
  /** 重开归档的命令是否在途。 */
  busy?: boolean;
  onSubmit: (password: string) => void;
  onCancel: () => void;
}

/**
 * 打开加密归档时的密码输入框。
 *
 * 解压路径的密码询问不在此处：spec §5.5 要求任务窗口在同一窗口内联询问、
 * 不另开对话框，由 `ProgressDialog` 内嵌 `PasswordPrompt` 实现。
 */
export function PasswordDialog({
  archiveName,
  error = "PasswordRequired",
  busy = false,
  onSubmit,
  onCancel,
}: PasswordDialogProps) {
  const t = useT();
  const containerRef = useFocusTrap();

  return (
    <div className="zx-modal" role="presentation">
      <section
        ref={containerRef}
        className="zx-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="zx-password-title"
        aria-busy={busy}
      >
        <header className="zx-dialog__header">
          <h2 className="zx-dialog__title" id="zx-password-title">
            {t("password.title")}
          </h2>
          {archiveName !== undefined && archiveName !== "" && (
            <p className="zx-dialog__file" title={archiveName}>
              {archiveName}
            </p>
          )}
        </header>

        {error === "WrongPassword" && (
          <p className="zx-dialog__error" role="alert">
            {t("errors.WrongPassword")}
          </p>
        )}

        <PasswordPrompt
          hint={t("password.hint")}
          busy={busy}
          submitLabel={t("common.open")}
          onSubmit={onSubmit}
          onCancel={onCancel}
        />
      </section>
    </div>
  );
}
