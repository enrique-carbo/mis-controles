import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MedicationDto } from "@/types";
import { MedicationManager } from "./MedicationManager";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

const medication: MedicationDto = {
  id: "med-1",
  profileId: "p1",
  name: "Enalapril",
  dosage: "10 mg",
  schedule: { kind: "daily", times: [{ time: "09:00", dose: null }] },
  scheduleSummary: "Todos los días 09:00",
  timezone: "UTC",
  startDate: "2026-12-01",
  endDate: null,
  prescriber: null,
  instructions: null,
  toleranceMinutes: 60,
  color: "#3b82f6",
};

describe("MedicationManager", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("carga el listado y guarda un medicamento nuevo", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [];
      if (command === "save_medication") return medication;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(
      await screen.findByText("No hay medicamentos cargados."),
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Agregar medicamento" }),
    );
    await user.type(screen.getByLabelText("Nombre"), "Enalapril");
    await user.type(screen.getByLabelText("Dosis base"), "10 mg");
    await user.click(
      screen.getByRole("button", { name: "Guardar medicamento" }),
    );

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("save_medication", {
        input: expect.objectContaining({
          id: undefined,
          name: "Enalapril",
          dosage: "10 mg",
          schedule: { kind: "daily", times: [{ time: "09:00", dose: null }] },
        }),
      }),
    );
    await waitFor(() =>
      expect(
        screen.queryByRole("button", { name: "Guardar medicamento" }),
      ).not.toBeInTheDocument(),
    );
  });

  it("precarga los datos al editar y conserva el id", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [medication];
      if (command === "save_medication") return medication;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Editar" }));
    expect(screen.getByLabelText("Nombre")).toHaveValue("Enalapril");
    expect(screen.getByLabelText("Dosis base")).toHaveValue("10 mg");

    await user.click(
      screen.getByRole("button", { name: "Guardar medicamento" }),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("save_medication", {
        input: expect.objectContaining({ id: "med-1", name: "Enalapril" }),
      }),
    );
  });
});
