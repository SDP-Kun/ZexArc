import { Fragment } from "react";

import { useT } from "../i18n";

interface BreadcrumbsProps {
  archiveName: string;
  currentDir: string;
  onNavigate: (path: string) => void;
}

/** 单栏视图顶部的路径面包屑；根目录只有归档名。 */
export function Breadcrumbs({
  archiveName,
  currentDir,
  onNavigate,
}: BreadcrumbsProps) {
  const t = useT();
  const segments = currentDir.split("/").filter((segment) => segment !== "");

  const crumbs = [
    { name: archiveName, path: "" },
    ...segments.map((segment, index) => ({
      name: segment,
      path: segments.slice(0, index + 1).join("/"),
    })),
  ];

  return (
    <nav className="zx-breadcrumbs" aria-label={t("view.browser")}>
      {crumbs.map((crumb, index) => (
        <Fragment key={crumb.path === "" ? "__root__" : crumb.path}>
          {index > 0 && (
            <span className="zx-breadcrumbs__sep" aria-hidden="true">
              /
            </span>
          )}
          <button
            type="button"
            className={`zx-breadcrumbs__crumb${
              index === crumbs.length - 1
                ? " zx-breadcrumbs__crumb--current"
                : ""
            }`}
            title={crumb.name}
            aria-current={
              index === crumbs.length - 1 ? "location" : undefined
            }
            onClick={() => onNavigate(crumb.path)}
          >
            {crumb.name}
          </button>
        </Fragment>
      ))}
    </nav>
  );
}
