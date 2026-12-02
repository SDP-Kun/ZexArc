import { useLayoutEffect, useState, type RefObject } from "react";

/**
 * 观察滚动容器高度；虚拟化计算与渲染上限共用同一个测量值。
 *
 * jsdom 量不到真实高度时返回 0，测试通过覆写 `clientHeight` 来固定窗口。
 */
export function useViewportHeight(ref: RefObject<HTMLDivElement | null>): number {
  const [height, setHeight] = useState(0);

  useLayoutEffect(() => {
    const element = ref.current;
    if (element === null) {
      return;
    }

    const update = () => {
      setHeight(element.clientHeight);
    };

    update();

    if (typeof ResizeObserver === "undefined") {
      return;
    }

    const observer = new ResizeObserver(update);
    observer.observe(element);

    return () => {
      observer.disconnect();
    };
  }, [ref]);

  return height;
}
