import {
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { toLocalDateISO } from "@/lib/date";
import type { MeasurementDto } from "@/types";
import { MeasurementHistory } from "./MeasurementHistory";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

function isoForDay(year: number, month: number, day: number, hour: number) {
  return new Date(year, month, day, hour, 0).toISOString();
}

describe("MeasurementHistory", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("muestra el calendario del mes, marca días con controles y abre el detalle", async () => {
    const user = userEvent.setup();
    const now = new Date();
    const year = now.getFullYear();
    const month = now.getMonth();

    const measurements: MeasurementDto[] = [
      {
        eventId: "e1",
        variableId: "blood_pressure",
        labelKey: "variables.blood_pressure.label",
        label: "Presión Arterial",
        unit: "mmHg",
        inputType: "composite",
        values: { sys: 120, dia: 80 },
        subFields: [
          { key: "sys", label: "Sistólica", unit: "mmHg" },
          { key: "dia", label: "Diastólica", unit: "mmHg" },
        ],
        measuredAt: isoForDay(year, month, 5, 9),
        note: "en reposo",
      },
      {
        eventId: "e2",
        variableId: "heart_rate",
        labelKey: "variables.heart_rate.label",
        label: "Frecuencia Cardíaca",
        unit: "lpm",
        inputType: "number",
        values: { value: 72 },
        subFields: [],
        measuredAt: isoForDay(year, month, 5, 18),
        note: null,
      },
    ];

    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_measurements") return measurements;
      throw new Error(`comando inesperado: ${command}`);
    });

    const { container } = render(<MeasurementHistory />);

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("list_measurements", {
        from: expect.any(String),
        to: expect.any(String),
        variableId: undefined,
      }),
    );

    const dayKey = toLocalDateISO(new Date(year, month, 5));
    await waitFor(() =>
      expect(
        container.querySelector(`[data-date="${dayKey}"]`),
      ).not.toBeNull(),
    );
    const dayButton = container.querySelector(
      `[data-date="${dayKey}"]`,
    ) as HTMLButtonElement;
    expect(dayButton).toHaveAttribute("aria-label", expect.stringContaining("2 registros"));

    expect(screen.getByText("Últimos controles")).toBeInTheDocument();
    await user.click(dayButton);

    const detail = screen.getByRole("region", { name: "Detalle del día" });
    expect(within(detail).getByText("Presión Arterial")).toBeInTheDocument();
    expect(within(detail).getByText("120/80 mmHg")).toBeInTheDocument();
    expect(
      within(detail).getByText("Frecuencia Cardíaca"),
    ).toBeInTheDocument();
    expect(within(detail).getByText("72 lpm")).toBeInTheDocument();
    expect(within(detail).getByText(/en reposo/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Cerrar día" }));
    expect(screen.getByText("Últimos controles")).toBeInTheDocument();
  });

  it("limpia el día seleccionado y recarga al cambiar variable o mes", async () => {
    const user = userEvent.setup();
    const now = new Date();
    const year = now.getFullYear();
    const month = now.getMonth();

    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_measurements") return [];
      throw new Error(`comando inesperado: ${command}`);
    });

    const dayKey = toLocalDateISO(new Date(year, month, 5));
    const { container } = render(<MeasurementHistory />);
    await screen.findByText("Sin registros de mediciones en este mes.");

    const dayButton = container.querySelector(
      `[data-date="${dayKey}"]`,
    ) as HTMLButtonElement;
    await user.click(dayButton);
    expect(screen.getByText("Detalle del día")).toBeInTheDocument();
    expect(
      screen.getByText("Sin registros de mediciones en este día."),
    ).toBeInTheDocument();

    await user.selectOptions(screen.getByLabelText("Variable"), "heart_rate");
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("list_measurements", {
        from: expect.any(String),
        to: expect.any(String),
        variableId: "heart_rate",
      }),
    );
    expect(screen.queryByText("Detalle del día")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Mes siguiente" }));
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenLastCalledWith("list_measurements", {
        from: expect.stringMatching(
          new RegExp(
            `^${new Date(year, month + 1, 1).getFullYear()}-${String(
              new Date(year, month + 1, 1).getMonth() + 1,
            ).padStart(2, "0")}-01$`,
          ),
        ),
        to: expect.any(String),
        variableId: "heart_rate",
      }),
    );
    expect(dayKey).toBeTruthy();
  });
});
