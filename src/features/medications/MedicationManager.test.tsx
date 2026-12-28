import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { todayLocalISO } from "@/lib/date";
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
  isTemporary: false,
  archivedAt: null,
};

const finishedMedication: MedicationDto = {
  ...medication,
  id: "med-2",
  name: "Amoxicilina",
  startDate: "2026-11-01",
  endDate: "2026-11-05",
  isTemporary: true,
};

const archivedMedication: MedicationDto = {
  ...medication,
  id: "med-3",
  name: "Ibuprofeno",
  archivedAt: "2026-12-01T12:00:00Z",
};

const finalizedChronic: MedicationDto = {
  ...medication,
  id: "med-4",
  name: "Losartán",
  startDate: "2026-01-01",
  endDate: "2026-12-20",
};

describe("MedicationManager", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  afterEach(() => {
    vi.restoreAllMocks();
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
      await screen.findByText("No hay medicamentos activos."),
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

  it("permite reactivar crónicos finalizados o archivados pero no temporales", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") {
        return [
          medication,
          finishedMedication,
          archivedMedication,
          finalizedChronic,
        ];
      }
      if (command === "reactivate_medication") return archivedMedication;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();
    expect(screen.queryByText("Amoxicilina")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Finalizados (3)" }));
    expect(screen.getByText("Amoxicilina")).toBeInTheDocument();
    expect(screen.getByText("Ibuprofeno")).toBeInTheDocument();
    expect(screen.getByText("Losartán")).toBeInTheDocument();
    expect(screen.getAllByText("Finalizado")).toHaveLength(2);
    expect(screen.getByText("Archivado")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Editar" })).toHaveLength(1);

    // Amoxicilina es temporal: no ofrece Reactivar; los crónicos sí.
    const reactivateButtons = screen.getAllByRole("button", {
      name: "Reactivar",
    });
    expect(reactivateButtons).toHaveLength(2);
    await user.click(reactivateButtons[0]);
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("reactivate_medication", {
        id: "med-3",
      }),
    );
  });

  it("archiva en lugar de borrar y pide confirmación", async () => {
    const user = userEvent.setup();
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(true);
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [medication];
      if (command === "archive_medication") return true;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Eliminar" }));
    expect(confirmSpy).toHaveBeenCalledWith(
      expect.stringContaining("conservará su historial"),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("archive_medication", {
        id: "med-1",
      }),
    );
  });

  it("finaliza el tratamiento poniendo la fecha de fin en hoy", async () => {
    const user = userEvent.setup();
    vi.spyOn(window, "confirm").mockReturnValue(true);
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [medication];
      if (command === "save_medication") return medication;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Finalizar" }));
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("save_medication", {
        input: expect.objectContaining({
          id: "med-1",
          name: "Enalapril",
          endDate: todayLocalISO(),
        }),
      }),
    );
  });
});
