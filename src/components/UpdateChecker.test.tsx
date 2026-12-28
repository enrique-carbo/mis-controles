import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { UpdateChecker } from "./UpdateChecker";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("UpdateChecker", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("informa cuando ya se está en la última versión", async () => {
    const user = userEvent.setup();
    mockInvoke.mockResolvedValue({
      currentVersion: "0.1.0",
      latestVersion: "0.1.0",
      updateAvailable: false,
      releaseUrl: null,
      publishedAt: null,
    });

    render(<UpdateChecker />);
    await user.click(
      screen.getByRole("button", { name: "Buscar actualizaciones" }),
    );

    expect(mockInvoke).toHaveBeenCalledWith("check_update", undefined);
    expect(
      await screen.findByText("Estás en la última versión (v0.1.0)."),
    ).toBeInTheDocument();
  });

  it("muestra la versión nueva y permite abrir el release", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "check_update") {
        return {
          currentVersion: "0.1.0",
          latestVersion: "0.2.0",
          updateAvailable: true,
          releaseUrl:
            "https://github.com/enrique-carbo/mis-controles/releases/tag/v0.2.0",
          publishedAt: "2026-12-28T10:00:00Z",
        };
      }
      if (command === "open_release_page") return undefined;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<UpdateChecker />);
    await user.click(
      screen.getByRole("button", { name: "Buscar actualizaciones" }),
    );
    expect(
      await screen.findByText(
        "Hay una versión nueva disponible: v0.2.0.",
      ),
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Ver release en GitHub" }),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("open_release_page", {
        url: "https://github.com/enrique-carbo/mis-controles/releases/tag/v0.2.0",
      }),
    );
  });

  it("muestra un error amable si falla la consulta", async () => {
    const user = userEvent.setup();
    mockInvoke.mockRejectedValue({
      code: "update_error",
      message: "sin red",
    });

    render(<UpdateChecker />);
    await user.click(
      screen.getByRole("button", { name: "Buscar actualizaciones" }),
    );

    expect(
      await screen.findByRole("alert"),
    ).toHaveTextContent("No se pudo consultar si hay actualizaciones.");
  });
});
