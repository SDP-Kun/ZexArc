import { useT } from "../i18n";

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

export function EmptyState() {
  const t = useT();

  return (
    <section className="zx-empty">
      <div className="zx-empty__card">
        <span className="zx-empty__icon" aria-hidden="true">
          <DropIcon />
        </span>
        <p className="zx-empty__title">{t("archive.empty")}</p>
        <p className="zx-empty__hint">{t("archive.formatsHint")}</p>
      </div>
    </section>
  );
}
