import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { VaultScreen } from "./VaultScreen";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("VaultScreen", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("crea el vault, muestra la frase de recuperación y exige confirmación", async () => {
    const user = userEvent.setup();
    const onUnlocked = vi.fn();

    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "platform_info") {
        return {
          isAndroid: false,
          keystoreAvailable: false,
          shareAvailable: false,
        };
      }
      if (command === "init_vault") {
        return {
          session: {
            profileId: "p1",
            displayName: "Mi historia",
            timezone: "UTC",
            sex: null,
            birthDate: null,
            memberId: "m1",
            role: "admin",
          },
          recoveryPhrase:
            "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about",
        };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<VaultScreen initialized={false} onUnlocked={onUnlocked} />);

    await user.type(
      screen.getByLabelText("Nombre del perfil"),
      "Mi historia",
    );
    await user.type(screen.getByLabelText("PIN"), "123456");
    await user.click(screen.getByRole("button", { name: "Crear vault" }));

    expect(
      await screen.findByText("Tu frase de recuperación"),
    ).toBeInTheDocument();
    expect(screen.getAllByText("abandon").length).toBe(11);
    expect(screen.getByText("about")).toBeInTheDocument();

    const continueButton = screen.getByRole("button", { name: "Continuar" });
    expect(continueButton).toBeDisabled();

    await user.click(
      screen.getByRole("checkbox", {
        name: /Guardé mi frase de recuperación/,
      }),
    );
    expect(continueButton).toBeEnabled();
    await user.click(continueButton);

    await waitFor(() => expect(onUnlocked).toHaveBeenCalledTimes(1));
    expect(onUnlocked.mock.calls[0][0]).toMatchObject({
      profileId: "p1",
      displayName: "Mi historia",
    });
  });

  it("desbloquea con PIN", async () => {
    const user = userEvent.setup();
    const onUnlocked = vi.fn();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "platform_info") {
        return {
          isAndroid: false,
          keystoreAvailable: false,
          shareAvailable: false,
        };
      }
      if (command === "unlock_vault") {
        return {
          profileId: "p1",
          displayName: "Mi historia",
          timezone: "UTC",
          sex: null,
          birthDate: null,
          memberId: "m1",
          role: "admin",
        };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<VaultScreen initialized onUnlocked={onUnlocked} />);
    await user.type(screen.getByLabelText("PIN"), "123456");
    await user.click(screen.getByRole("button", { name: "Desbloquear" }));

    await waitFor(() => expect(onUnlocked).toHaveBeenCalledTimes(1));
    expect(mockInvoke).toHaveBeenCalledWith("unlock_vault", {
      pin: "123456",
    });
  });
});
