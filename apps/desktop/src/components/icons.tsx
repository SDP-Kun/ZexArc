/** 行内使用的小图标；颜色统一走 `currentColor`，由 CSS token 控制。 */

export function FolderIcon() {
  return (
    <svg
      className="zx-row-icon"
      viewBox="0 0 16 16"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M1.75 4.25c0-.55.45-1 1-1h3.1l1.4 1.5h5.4c.55 0 1 .45 1 1v6c0 .55-.45 1-1 1h-9.9c-.55 0-1-.45-1-1v-7.5Z" />
    </svg>
  );
}

export function FileIcon() {
  return (
    <svg
      className="zx-row-icon"
      viewBox="0 0 16 16"
      width="15"
      height="15"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.4"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="M3.25 1.75h5.6l3.9 3.9v8.6h-9.5V1.75Z" />
      <path d="M8.75 1.95V5.75h3.8" />
    </svg>
  );
}

export function ChevronIcon() {
  return (
    <svg
      viewBox="0 0 12 12"
      width="11"
      height="11"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path d="m4.5 2.5 3.5 3.5-3.5 3.5" />
    </svg>
  );
}
