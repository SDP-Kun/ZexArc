import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { fitMenuPosition } from "../lib/menu";

/** 菜单项：点击后执行动作并关闭菜单。 */
export interface ContextMenuItem {
  label: string;
  onSelect: () => void;
  /**
   * 单选菜单项的选中状态；设置后渲染为 `menuitemradio`，
   * 不设置时保持普通 `menuitem`（右键动作菜单不变）。
   */
  checked?: boolean;
}

interface ContextMenuProps {
  /** 打开菜单的光标位置（视口坐标）。 */
  x: number;
  y: number;
  items: ContextMenuItem[];
  /** 菜单的无障碍名称。 */
  ariaLabel: string;
  /** 菜单底部的提示行（如编码覆盖的适用范围说明）；缺省不渲染。 */
  hint?: string;
  onClose: () => void;
}

/** 菜单与视口边缘的最小间距（px）。 */
const EDGE_MARGIN = 4;

/**
 * 固定定位的右键菜单。
 *
 * 打开后量一次真实尺寸，靠近窗口右侧/底部时向内翻转；点击外部、按 Escape
 * 或任意滚动都会关闭。
 */
export function ContextMenu({
  x,
  y,
  items,
  ariaLabel,
  hint,
  onClose,
}: ContextMenuProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: x, top: y });

  useLayoutEffect(() => {
    const menu = ref.current;
    if (menu === null) {
      return;
    }

    const rect = menu.getBoundingClientRect();
    setPosition(
      fitMenuPosition(
        x,
        y,
        rect.width,
        rect.height,
        window.innerWidth,
        window.innerHeight,
        EDGE_MARGIN,
      ),
    );
  }, [x, y]);

  useEffect(() => {
    const handlePointerDown = (event: MouseEvent) => {
      if (ref.current?.contains(event.target as Node)) {
        return;
      }
      onClose();
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onClose();
      }
    };
    const handleScroll = () => {
      onClose();
    };

    document.addEventListener("mousedown", handlePointerDown, true);
    document.addEventListener("keydown", handleKeyDown);
    document.addEventListener("scroll", handleScroll, true);
    window.addEventListener("resize", handleScroll);

    return () => {
      document.removeEventListener("mousedown", handlePointerDown, true);
      document.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("scroll", handleScroll, true);
      window.removeEventListener("resize", handleScroll);
    };
  }, [onClose]);

  return (
    <div
      ref={ref}
      className="zx-menu"
      role="menu"
      aria-label={ariaLabel}
      style={{ left: `${position.left}px`, top: `${position.top}px` }}
    >
      {items.map((item) => (
        <button
          key={item.label}
          type="button"
          className="zx-menu__item"
          role={item.checked === undefined ? "menuitem" : "menuitemradio"}
          {...(item.checked === undefined ? {} : { "aria-checked": item.checked })}
          onClick={item.onSelect}
        >
          {item.label}
        </button>
      ))}
      {hint !== undefined && (
        <p className="zx-menu__hint" role="note">
          {hint}
        </p>
      )}
    </div>
  );
}
