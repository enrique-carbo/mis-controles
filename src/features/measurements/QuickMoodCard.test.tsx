import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { todayLocalISO } from "@/lib/date";
import { QuickMoodCard } from "./QuickMoodCard";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("QuickMoodCard", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("registra el ánimo una sola vez al día y luego desaparece", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_measurements") return [];
      if (command === "log_measurements") return { created: 1 };
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<QuickMoodCard />);

    expect(
      await screen.findByText("Registro rápido de ánimo"),
    ).toBeInTheDocument();
    const today = todayLocalISO();
    expect(mockInvoke).toHaveBeenCalledWith("list_measurements", {
      from: today,
      to: today,
      variableId: "mood",
    });

    await user.click(screen.getByRole("button", { name: "Ánimo 4 de 5" }));

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("log_measurements", {
        input: expect.objectContaining({
          measuredAt: expect.any(String),
          entries: [
            expect.objectContaining({
              variableId: "mood",
              values: { value: 4 },
              snapshot: expect.objectContaining({
                variableId: "mood",
                labelKey: "variables.mood.label",
                label: "Ánimo",
                unit: "/5",
                inputType: "range",
              }),
            }),
          ],
        }),
      }),
    );
    await waitFor(() =>
      expect(
        screen.queryByText("Registro rápido de ánimo"),
      ).not.toBeInTheDocument(),
    );
  });

  it("no se muestra si el ánimo de hoy ya fue registrado", async () => {
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_measurements") {
        return [{ eventId: "evt-mood", variableId: "mood" }];
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<QuickMoodCard />);

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("list_measurements", {
        from: todayLocalISO(),
        to: todayLocalISO(),
        variableId: "mood",
      }),
    );
    expect(
      screen.queryByText("Registro rápido de ánimo"),
    ).not.toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "log_measurements",
      expect.anything(),
    );
  });

  it("deshabilita el registro en modo solo lectura", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_measurements") return [];
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<QuickMoodCard readOnly />);

    expect(
      await screen.findByText(
        "Solo lectura: tu rol no permite registrar ánimo.",
      ),
    ).toBeInTheDocument();
    for (const value of [1, 2, 3, 4, 5]) {
      expect(
        screen.getByRole("button", { name: `Ánimo ${value} de 5` }),
      ).toBeDisabled();
    }
    await user.click(screen.getByRole("button", { name: "Ánimo 3 de 5" }));
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "log_measurements",
      expect.anything(),
    );
  });
});
