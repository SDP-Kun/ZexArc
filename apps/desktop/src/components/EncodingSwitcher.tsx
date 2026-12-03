import { useRef, useState } from "react";

import { ContextMenu } from "./ContextMenu";
import { useT } from "../i18n";
import {
  ENCODING_OPTIONS,
  currentEncodingSetting,
} from "../lib/encoding";
import { useArchiveStore } from "../store/useArchiveStore";
import { useSettingsStore } from "../store/useSettingsStore";

/**
 * 状态栏里的文件名编码切换控件。
 *
 * 当前值来自 `ArchiveListing.encoding`（Auto 时显示 Auto，见
 * [`currentEncodingSetting`]）；选择新编码会**重新打开当前归档**——编码在
 * `open` 时锁死，没有热切换。菜单底部的提示行说明覆盖的真实能力边界：
 * zip/tar/rar 重解码原始字节是真修复，7z 与压缩流只有启发式猜测。
 */
export function EncodingSwitcher() {
  const t = useT();
  const status = useArchiveStore((state) => state.status);
  const archivePath = useArchiveStore((state) => state.archivePath);
  const encodingHint = useArchiveStore((state) => state.encodingHint);
  const listingEncoding = useArchiveStore((state) => state.encoding);
  const reopenWithEncoding = useArchiveStore(
    (state) => state.reopenWithEncoding,
  );
  const defaultEncoding = useSettingsStore((state) => state.defaultEncoding);

  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  // 外部点击关闭也命中触发按钮自身的 mousedown；那次之后的 click 不再重开。
  const suppressClickRef = useRef(false);

  const open = menu !== null;
  const hasArchive = status === "ready" && archivePath !== null;
  // 未打开归档时显示设置里的默认值（下一个归档会用它），但不可切换。
  const selected = hasArchive
    ? currentEncodingSetting(encodingHint, listingEncoding)
    : defaultEncoding;
  const selectedOption =
    ENCODING_OPTIONS.find((option) => option.value === selected) ??
    ENCODING_OPTIONS[0];

  const items = ENCODING_OPTIONS.map((option) => ({
    label: t(option.labelKey),
    checked: selected === option.value,
    onSelect: () => {
      setMenu(null);
      if (option.value !== selected) {
        void reopenWithEncoding(option.value);
      }
    },
  }));

  return (
    <>
      <button
        type="button"
        className="zx-statusbar__encoding"
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={!hasArchive}
        title={t("encoding.label")}
        onMouseDown={() => {
          suppressClickRef.current = open;
        }}
        onClick={(event) => {
          if (suppressClickRef.current) {
            suppressClickRef.current = false;
            return;
          }
          const rect = event.currentTarget.getBoundingClientRect();
          setMenu({ x: rect.left, y: rect.bottom });
        }}
      >
        {t("encoding.current", { name: t(selectedOption.labelKey) })}
      </button>
      {menu !== null && (
        <ContextMenu
          x={menu.x}
          y={menu.y}
          items={items}
          ariaLabel={t("encoding.label")}
          hint={t("encoding.hint")}
          onClose={() => setMenu(null)}
        />
      )}
    </>
  );
}
