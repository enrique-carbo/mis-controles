import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DailyDosesDto } from "@/types";
import { MedicationLog } from "./MedicationLog";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

function pendingDoses(): DailyDosesDto {
  return {
    date: "2026-12-18",
    slots: [
      {
        medicationId: "med-1",
        medicationName: "Enalapril",
        scheduledAt: "2026-12-18T12:00:00.000Z",
        status: "pending",
        overdue: false,
        expectedDose: "10 mg",
      },
    ],
    summary: {
      expected: 1,
      taken: 0,
      late: 0,
      omitted: 0,
      pending: 1,
      unrecorded: 0,
      adherencePercent: 0,
    },
  };
}

function takenDoses(): DailyDosesDto {
  return {
    ...pendingDoses(),
    slots: [
      {
        ...pendingDoses().slots[0],
        status: "taken",
      },
    ],
    summary: {
      expected: 1,
      taken: 1,
      late: 0,
      omitted: 0,
      pending: 0,
      unrecorded: 0,
      adherencePercent: 100,
    },
  };
}

function omittedDoses(): DailyDosesDto {
  return {
    ...pendingDoses(),
    slots: [
      {
        ...pendingDoses().slots[0],
        status: "omitted",
      },
    ],
    summary: {
      expected: 1,
      taken: 0,
      late: 0,
      omitted: 1,
      pending: 0,
      unrecorded: 0,
      adherencePercent: 0,
    },
  };
}

describe("MedicationLog", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("registra una toma en dos toques", async () => {
    const user = userEvent.setup();
    let recorded = false;
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "get_daily_doses") {
        return recorded ? takenDoses() : pendingDoses();
      }
      if (command === "record_dose_taken") {
        recorded = true;
        return {
          eventId: "evt-1",
          status: "taken",
        };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationLog />);

    const doseButton = await screen.findByRole("button", {
      name: /Enalapril/,
    });
    expect(screen.getByText(/10 mg/)).toBeInTheDocument();

    // Primer toque: abre la confirmación (no registra todavía).
    await user.click(doseButton);
    expect(
      screen.getByText("¿Registrar la toma de esta dosis?"),
    ).toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "record_dose_taken",
      expect.anything(),
    );

    // Segundo toque: confirma.
    await user.click(
      screen.getByRole("button", { name: "Confirmar toma" }),
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("record_dose_taken", {
        medicationId: "med-1",
        scheduledAt: "2026-12-18T12:00:00.000Z",
      });
    });
    expect(await screen.findByText("Tomada")).toBeInTheDocument();
    expect(screen.getByText("100%")).toBeInTheDocument();
  });

  it("permite omitir una dosis con motivo", async () => {
    const user = userEvent.setup();
    let omitted = false;
    mockInvoke.mockImplementation(
      async (command: string, args?: unknown) => {
        if (command === "get_daily_doses") {
          return omitted ? omittedDoses() : pendingDoses();
        }
        if (command === "record_dose_omitted") {
          omitted = true;
          expect(args).toEqual({
            medicationId: "med-1",
            scheduledAt: "2026-12-18T12:00:00.000Z",
            reason: "sin stock",
          });
          return { eventId: "evt-2", status: "omitted" };
        }
        throw new Error(`comando inesperado: ${command}`);
      },
    );

    render(<MedicationLog />);

    const doseButton = await screen.findByRole("button", {
      name: /Enalapril/,
    });
    await user.click(doseButton);
    await user.click(screen.getByRole("button", { name: "Omitir dosis" }));

    const reasonInput = screen.getByLabelText(
      "Motivo de omisión (opcional)",
    );
    await user.type(reasonInput, "sin stock");
    await user.click(
      screen.getByRole("button", { name: "Confirmar omisión" }),
    );

    await waitFor(() => {
      expect(mockInvoke).toHaveBeenCalledWith("record_dose_omitted", {
        medicationId: "med-1",
        scheduledAt: "2026-12-18T12:00:00.000Z",
        reason: "sin stock",
      });
    });
    expect(await screen.findByText("Omitida")).toBeInTheDocument();
  });

  it("muestra Sin registro para una dosis vencida y permite regularizarla", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "get_daily_doses") {
        return {
          ...pendingDoses(),
          slots: [
            {
              ...pendingDoses().slots[0],
              status: "unrecorded",
              overdue: false,
            },
          ],
          summary: {
            expected: 1,
            taken: 0,
            late: 0,
            omitted: 0,
            pending: 0,
            unrecorded: 1,
            adherencePercent: 0,
          },
        };
      }
      if (command === "record_dose_taken") {
        return { eventId: "evt-3", status: "late" };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationLog />);

    expect(await screen.findByText("Sin registro")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Enalapril/ }));
    expect(
      screen.getByText("¿Registrar la toma de esta dosis?"),
    ).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: "Confirmar toma" }),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("record_dose_taken", {
        medicationId: "med-1",
        scheduledAt: "2026-12-18T12:00:00.000Z",
      }),
    );
  });
});
