import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import en from "../../locales/en.json";
import es from "../../locales/es.json";
import { commandErrorMessage } from "@/lib/commands";
import { LanguageToggle } from "@/components/LanguageToggle";
import i18n from "./index";

function leafKeys(value: unknown, prefix = ""): string[] {
  if (typeof value !== "object" || value === null) {
    return [prefix];
  }
  return Object.entries(value as Record<string, unknown>).flatMap(
    ([key, child]) => leafKeys(child, prefix ? `${prefix}.${key}` : key),
  );
}

function leafValues(value: unknown, prefix = ""): Array<[string, unknown]> {
  if (typeof value !== "object" || value === null) {
    return [[prefix, value]];
  }
  return Object.entries(value as Record<string, unknown>).flatMap(
    ([key, child]) => leafValues(child, prefix ? `${prefix}.${key}` : key),
  );
}

describe("i18n", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("es");
  });

  afterEach(async () => {
    await i18n.changeLanguage("es");
    window.localStorage.clear();
  });

  it("mantiene las mismas claves y textos no vacíos en español e inglés", () => {
    const esKeys = leafKeys(es).sort();
    const enKeys = leafKeys(en).sort();
    expect(enKeys).toEqual(esKeys);

    for (const [key, value] of leafValues(es)) {
      expect(typeof value, `es.${key}`).toBe("string");
      expect(String(value).trim().length, `es.${key}`).toBeGreaterThan(0);
    }
    for (const [key, value] of leafValues(en)) {
      expect(typeof value, `en.${key}`).toBe("string");
      expect(String(value).trim().length, `en.${key}`).toBeGreaterThan(0);
    }
  });

  it("cambia de idioma, actualiza <html lang> y persiste la preferencia no sensible", async () => {
    const user = userEvent.setup();
    render(<LanguageToggle />);

    const button = screen.getByRole("button", { name: "Cambiar idioma" });
    expect(button).toHaveTextContent("ES");
    expect(document.documentElement.lang).toBe("es");

    await user.click(button);

    expect(button).toHaveTextContent("EN");
    expect(document.documentElement.lang).toBe("en");
    expect(window.localStorage.getItem("miscontroles.language")).toBe("en");
    expect(i18n.t("nav.today")).toBe("Today");
  });

  it("traduce los códigos de error de los comandos al idioma activo", async () => {
    expect(
      commandErrorMessage({ code: "invalid_pin", message: "PIN incorrecto" }),
    ).toBe("PIN incorrecto.");
    expect(
      commandErrorMessage({
        code: "too_many_attempts",
        message: "Demasiados intentos fallidos. Probá de nuevo en 42 segundo(s).",
      }),
    ).toBe("Demasiados intentos fallidos. Probá de nuevo en 42 segundo(s).");
    expect(
      commandErrorMessage({ code: "desconocido", message: "detalle" }),
    ).toBe("detalle");
    expect(commandErrorMessage(null)).toBe("Ocurrió un error inesperado.");

    await i18n.changeLanguage("en");
    expect(
      commandErrorMessage({ code: "invalid_pin", message: "PIN incorrecto" }),
    ).toBe("Incorrect PIN.");
    expect(
      commandErrorMessage({
        code: "too_many_attempts",
        message: "Demasiados intentos fallidos. Probá de nuevo en 15 segundo(s).",
      }),
    ).toBe("Too many failed attempts. Try again in 15 second(s).");
  });
});
