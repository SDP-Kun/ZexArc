import { useState } from "react";

import { useT } from "../i18n";
import type { AskRequest } from "../lib/doubleClickRunner";
import { ENCODING_OPTIONS, type EncodingSetting } from "../lib/encoding";
import type { ConflictSetting } from "../lib/settings";
import { useFocusTrap } from "./useFocusTrap";

interface DoubleClickDialogProps {
  /** 已解析出的目标与默认参数；对话框只允许改冲突策略、编码与开文件夹。 */
  request: AskRequest;
  /** 确认后的解压是否已在途；期间所有控件不可再次触发。 */
  busy?: boolean;
  onConfirm: (
    conflict: ConflictSetting,
    encoding: EncodingSetting,
    openFolderAfter: boolean,
  ) => void;
  onCancel: () => void;
}

/** 取 Windows / POSIX 路径的文件名。 */
function baseName(path: string): string {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index >= 0 ? path.slice(index + 1) : path;
}

/**
 * 「先询问」动作的确认框。
 *
 * 目标路径与归档名来自解析结果，只读展示；用户可以改冲突策略、文件名编码
 * 与「解压后打开文件夹」。未点「解压」时上层不会打开或解压任何东西。
 */
export function DoubleClickDialog({
  request,
  busy = false,
  onConfirm,
  onCancel,
}: DoubleClickDialogProps) {
  const t = useT();
  const containerRef = useFocusTrap();
  const [conflict, setConflict] = useState<ConflictSetting>(request.conflict);
  const [encoding, setEncoding] = useState<EncodingSetting>(request.encoding);
  const [openFolderAfter, setOpenFolderAfter] = useState(
    request.openFolderAfter,
  );

  const conflictOptions: readonly { value: ConflictSetting; label: string }[] =
    [
      { value: "overwrite", label: t("settings.conflictOverwrite") },
      { value: "skip", label: t("settings.conflictSkip") },
    ];
  const openFolderLabel = t("doubleClickAsk.openFolder");

  return (
    <div className="zx-modal" role="presentation">
      <section
        ref={containerRef}
        className="zx-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="zx-double-click-ask-title"
        aria-busy={busy}
      >
        <header className="zx-dialog__header">
          <h2 className="zx-dialog__title" id="zx-double-click-ask-title">
            {t("doubleClickAsk.title")}
          </h2>
          <p className="zx-dialog__file" title={request.archivePath}>
            {baseName(request.archivePath)}
          </p>
        </header>

        <p className="zx-dialog__label">{t("doubleClickAsk.destination")}</p>
        <p className="zx-dialog__path" title={request.dest}>
          {request.dest}
        </p>

        <div className="zx-settings__choice">
          <span className="zx-settings__legend">{t("settings.conflict")}</span>
          <div
            className="zx-choice-group"
            role="radiogroup"
            aria-label={t("settings.conflict")}
          >
            {conflictOptions.map((option) => (
              <button
                key={option.value}
                type="button"
                className="zx-choice"
                role="radio"
                aria-checked={conflict === option.value}
                disabled={busy}
                onClick={() => setConflict(option.value)}
              >
                {option.label}
              </button>
            ))}
          </div>
        </div>

        <div className="zx-settings__choice">
          <span className="zx-settings__legend">
            {t("settings.defaultEncoding")}
          </span>
          <div
            className="zx-choice-group"
            role="radiogroup"
            aria-label={t("settings.defaultEncoding")}
          >
            {ENCODING_OPTIONS.map((option) => (
              <button
                key={option.value}
                type="button"
                className="zx-choice"
                role="radio"
                aria-checked={encoding === option.value}
                disabled={busy}
                onClick={() => setEncoding(option.value)}
              >
                {t(option.labelKey)}
              </button>
            ))}
          </div>
        </div>

        <div className="zx-settings__row">
          <div className="zx-settings__row-text">
            <span className="zx-settings__label">{openFolderLabel}</span>
          </div>
          <button
            type="button"
            className="zx-switch"
            role="switch"
            aria-checked={openFolderAfter}
            aria-label={openFolderLabel}
            disabled={busy}
            onClick={() => setOpenFolderAfter((current) => !current)}
          >
            <span className="zx-switch__thumb" />
          </button>
        </div>

        <footer className="zx-dialog__actions">
          <button
            type="button"
            className="zx-button"
            disabled={busy}
            autoFocus
            onClick={onCancel}
          >
            {t("common.cancel")}
          </button>
          <button
            type="button"
            className="zx-button zx-button--primary"
            disabled={busy}
            onClick={() => onConfirm(conflict, encoding, openFolderAfter)}
          >
            {t("doubleClickAsk.confirm")}
          </button>
        </footer>
      </section>
    </div>
  );
}
