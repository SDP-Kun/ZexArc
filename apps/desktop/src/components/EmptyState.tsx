import { useT } from "../i18n";

interface EmptyStateProps {
  /** 打开失败时的本地化文案；无错误时为 null。 */
  error?: string | null;
  /** 正在读取归档时替换主提示。 */
  busy?: boolean;
}

function DropIcon() {
  return (
    <svg
      viewBox="0 0 24 24"
      width="28"
      height="28"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M3.5 8.5h17v11h-17v-11Z" />
      <path d="M2.5 4.5h19v4h-19v-4Z" />
      <path d="M10.5 12.5h3v3.5h-3v-3.5Z" />
      <path d="M12 18.5v-1" />
    </svg>
  );
}

export function EmptyState({ error = null, busy = false }: EmptyStateProps) {
  const t = useT();

  return (
    <section className="zx-empty">
      <div className="zx-empty__card">
        <span className="zx-empty__icon" aria-hidden="true">
          <DropIcon />
        </span>
        <p className="zx-empty__title">
          {busy ? t("archive.loading") : t("archive.empty")}
        </p>
        <p className="zx-empty__hint">{t("archive.formatsHint")}</p>
        {error !== null && (
          <p className="zx-empty__error" role="alert">
            {error}
          </p>
        )}
      </div>
    </section>
  );
}
