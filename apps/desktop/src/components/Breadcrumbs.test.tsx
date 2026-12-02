import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import i18n from "../i18n";
import { Breadcrumbs } from "./Breadcrumbs";

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("Breadcrumbs", () => {
  it("shows only the archive name at the root", () => {
    render(
      <Breadcrumbs
        archiveName="sample.zip"
        currentDir=""
        onNavigate={() => undefined}
      />,
    );

    expect(
      screen.getByRole("button", { name: "sample.zip" }),
    ).toHaveAttribute("aria-current", "location");
    expect(screen.getAllByRole("button")).toHaveLength(1);
  });

  it("renders every path segment and navigates on click", () => {
    const onNavigate = vi.fn();
    render(
      <Breadcrumbs
        archiveName="sample.zip"
        currentDir="alpha/b"
        onNavigate={onNavigate}
      />,
    );

    expect(screen.getByRole("button", { name: "alpha" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "b" })).toHaveAttribute(
      "aria-current",
      "location",
    );

    fireEvent.click(screen.getByRole("button", { name: "alpha" }));
    expect(onNavigate).toHaveBeenCalledWith("alpha");

    fireEvent.click(screen.getByRole("button", { name: "sample.zip" }));
    expect(onNavigate).toHaveBeenCalledWith("");
  });

  it("does not collide with a top-level directory named root", () => {
    const consoleError = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);

    render(
      <Breadcrumbs
        archiveName="sample.zip"
        currentDir="root"
        onNavigate={() => undefined}
      />,
    );

    expect(screen.getByRole("button", { name: "root" })).toHaveAttribute(
      "aria-current",
      "location",
    );
    expect(consoleError).not.toHaveBeenCalled();
  });
});
