import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { THEME_STORAGE_KEY, useTheme } from "@/lib/theme";
import { ThemeToggle } from "./ThemeToggle";

describe("ThemeToggle", () => {
  beforeEach(() => {
    useTheme.getState().setTheme("light");
    window.localStorage.clear();
  });

  it("alterna tema claro/oscuro, actualiza <html> y persiste la preferencia", async () => {
    const user = userEvent.setup();
    render(<ThemeToggle />);

    const toDark = screen.getByRole("button", {
      name: "Cambiar a tema oscuro",
    });
    expect(document.documentElement.classList.contains("dark")).toBe(false);

    await user.click(toDark);

    expect(
      screen.getByRole("button", { name: "Cambiar a tema claro" }),
    ).toBeInTheDocument();
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(document.documentElement.dataset.theme).toBe("dark");
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe("dark");

    await user.click(
      screen.getByRole("button", { name: "Cambiar a tema claro" }),
    );
    expect(document.documentElement.classList.contains("dark")).toBe(false);
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe("light");
  });
});
