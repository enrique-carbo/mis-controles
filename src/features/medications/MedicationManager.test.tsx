import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MedicationDto } from "@/types";
import { todayLocalISO } from "@/lib/date";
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
  finishedAt: null,
  hasDoses: false,
};

const finishedTemporary: MedicationDto = {
  ...medication,
  id: "med-2",
  name: "Amoxicilina",
  startDate: "2026-11-01",
  endDate: "2026-11-05",
  isTemporary: true,
  hasDoses: true,
};

const finishedChronic: MedicationDto = {
  ...medication,
  id: "med-3",
  name: "Losartán",
  startDate: "2026-01-01",
  endDate: "2026-12-20",
  finishedAt: "2026-12-20T12:00:00Z",
  hasDoses: true,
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

  it("guarda única dosis como tratamiento temporal de un solo día", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [];
      if (command === "save_medication") {
        return {
          ...medication,
          schedule: { kind: "single", time: "09:00" },
          isTemporary: true,
          endDate: todayLocalISO(),
        };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    await screen.findByText("No hay medicamentos activos.");

    await user.click(
      screen.getByRole("button", { name: "Agregar medicamento" }),
    );
    await user.type(screen.getByLabelText("Nombre"), "Vacuna gripe");
    await user.click(screen.getByRole("button", { name: "Única dosis" }));

    expect(
      screen.getByText(/tratamiento temporal de un día/),
    ).toBeInTheDocument();
    expect(
      screen.queryByLabelText("Tratamiento temporal (con fecha de fin)"),
    ).not.toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Guardar medicamento" }),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("save_medication", {
        input: expect.objectContaining({
          name: "Vacuna gripe",
          schedule: { kind: "single", time: "09:00" },
          isTemporary: true,
          startDate: todayLocalISO(),
          endDate: todayLocalISO(),
        }),
      }),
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

  it("finalizados quedan solo lectura y solo los crónicos permiten reactivar", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") {
        return [medication, finishedTemporary, finishedChronic];
      }
      if (command === "reactivate_medication") return finishedChronic;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();
    expect(screen.queryByText("Amoxicilina")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Finalizados (2)" }));
    expect(screen.getByText("Amoxicilina")).toBeInTheDocument();
    expect(screen.getByText("Losartán")).toBeInTheDocument();
    expect(screen.getAllByText("Finalizado")).toHaveLength(2);
    expect(screen.getAllByRole("button", { name: "Editar" })).toHaveLength(1);

    // Amoxicilina es temporal: no ofrece Reactivar; Losartán crónico sí.
    const reactivateButtons = screen.getAllByRole("button", {
      name: "Reactivar",
    });
    expect(reactivateButtons).toHaveLength(1);
    await user.click(reactivateButtons[0]);
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("reactivate_medication", {
        id: "med-3",
      }),
    );
  });

  it("finaliza el tratamiento en el momento y pide confirmación", async () => {
    const user = userEvent.setup();
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(true);
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [medication];
      if (command === "finish_medication") return medication;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Finalizar" }));
    expect(confirmSpy).toHaveBeenCalledWith(
      expect.stringContaining("Se moverá a Finalizados ahora"),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("finish_medication", {
        id: "med-1",
      }),
    );
  });

  it("permite eliminar desde el formulario solo si nunca tuvo tomas", async () => {
    const user = userEvent.setup();
    const confirmSpy = vi.spyOn(window, "confirm").mockReturnValue(true);
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") return [medication];
      if (command === "delete_medication") return true;
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Eliminar" }),
    ).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Editar" }));
    await user.click(screen.getByRole("button", { name: "Eliminar" }));
    expect(confirmSpy).toHaveBeenCalledWith(
      expect.stringContaining("nunca tuvo tomas"),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("delete_medication", {
        id: "med-1",
      }),
    );
  });

  it("oculta Eliminar en el formulario si el medicamento ya tiene tomas", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_medications") {
        return [{ ...medication, hasDoses: true }];
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationManager />);
    expect(await screen.findByText("Enalapril")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Editar" }));
    expect(
      screen.queryByRole("button", { name: "Eliminar" }),
    ).not.toBeInTheDocument();
  });
});
