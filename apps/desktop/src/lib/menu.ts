/** 固定定位菜单的左上角坐标。 */
export interface MenuPosition {
  left: number;
  top: number;
}

/**
 * 把右键菜单放在光标处；空间不足时向窗口内侧翻转。
 *
 * 水平方向优先放在光标右侧，放不下就翻到光标左侧；垂直方向同理。
 * 翻转后仍超出视口（菜单比视口还大）时夹到 `margin`。
 */
export function fitMenuPosition(
  anchorX: number,
  anchorY: number,
  menuWidth: number,
  menuHeight: number,
  viewportWidth: number,
  viewportHeight: number,
  margin = 0,
): MenuPosition {
  const left =
    anchorX + menuWidth <= viewportWidth - margin
      ? anchorX
      : Math.max(margin, anchorX - menuWidth);

  const top =
    anchorY + menuHeight <= viewportHeight - margin
      ? anchorY
      : Math.max(margin, anchorY - menuHeight);

  return { left, top };
}
