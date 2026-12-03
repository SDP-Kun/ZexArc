import { useId, useState } from "react";

import { useT } from "../i18n";

export interface PasswordPromptProps {
  /** 密码类错误的补充提示；显示在输入框上方。 */
  hint?: string | null;
  /** 独立的第二条提示（如「密码不保存」政策）；显示在 `hint` 之后。 */
  note?: string | null;
  /** 提交回调；拿到用户输入的非空密码。 */
  onSubmit: (password: string) => void;
  /** 提供时渲染取消按钮（对话框场景）。 */
  onCancel?: () => void;
  /** 提交按钮文案；缺省「重试」。 */
  submitLabel?: string;
  /** 命令在途时禁用输入与提交。 */
  busy?: boolean;
}

/**
 * 密码输入表单，`ProgressDialog`（内联）与 `PasswordDialog`（打开归档）共用。
 *
 * 输入只存于本组件的受控状态：提交后立即清空、组件卸载后彻底消失。
 * 密码不持久化、不写日志、不进错误 `detail`。
 */
export function PasswordPrompt({
  hint = null,
  note = null,
  onSubmit,
  onCancel,
  submitLabel,
  busy = false,
}: PasswordPromptProps) {
  const t = useT();
  const inputId = useId();
  const [password, setPassword] = useState("");
  // 空密码与「未提供」等价（后端如此解释），因此未输入时不允许提交。
  const canSubmit = password.length > 0 && !busy;

  return (
    <form
      className="zx-password"
      onSubmit={(event) => {
        event.preventDefault();
        if (!canSubmit) {
          return;
        }
        onSubmit(password);
        setPassword("");
      }}
    >
      {hint !== null && <p className="zx-dialog__hint">{hint}</p>}
      {note !== null && <p className="zx-dialog__hint">{note}</p>}
      <label className="zx-dialog__label" htmlFor={inputId}>
        {t("password.label")}
      </label>
      <input
        id={inputId}
        className="zx-password__input"
        type="password"
        value={password}
        autoComplete="off"
        spellCheck={false}
        disabled={busy}
        onChange={(event) => setPassword(event.target.value)}
      />
      <footer className="zx-dialog__actions">
        {onCancel !== undefined && (
          <button
            type="button"
            className="zx-button"
            disabled={busy}
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
        )}
        <button
          type="submit"
          className="zx-button zx-button--primary"
          disabled={!canSubmit}
        >
          {submitLabel ?? t("common.retry")}
        </button>
      </footer>
    </form>
  );
}
