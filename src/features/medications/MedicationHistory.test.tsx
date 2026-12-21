import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { toLocalDateISO } from "@/lib/date";
import { MedicationHistory } from "./MedicationHistory";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("MedicationHistory", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("muestra los indicadores de dosis tomadas y omitidas del historial", async () => {
    const user = userEvent.setup();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "get_dose_range") {
        return {
          slots: [
            {
              medicationId: "med-1",
              medicationName: "Enalapril",
              scheduledAt: "2026-12-10T12:00:00Z",
              status: "taken",
              overdue: false,
              expectedDose: "10 mg",
            },
            {
              medicationId: "med-1",
              medicationName: "Enalapril",
              scheduledAt: "2026-12-11T12:00:00Z",
              status: "omitted",
              overdue: false,
              expectedDose: "10 mg",
            },
          ],
          summary: {
            expected: 2,
            taken: 1,
            late: 0,
            omitted: 1,
            pending: 0,
            adherencePercent: 50,
          },
        };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<MedicationHistory />);

    expect(await screen.findByText(/Enalapril/)).toBeInTheDocument();
    expect(screen.getByText(/10 mg/)).toBeInTheDocument();
    expect(screen.getByText("Adherencia: 50%")).toBeInTheDocument();
    expect(
      document.querySelectorAll(".bg-\\(--color-success-dot\\)").length,
    ).toBeGreaterThan(0);

    const dayKey = toLocalDateISO(new Date("2026-12-10T12:00:00Z"));
    const dayButton = document.querySelector(
      `[data-date="${dayKey}"]`,
    ) as HTMLButtonElement | null;
    expect(dayButton).not.toBeNull();
    await user.click(dayButton!);

    expect(await screen.findByText("Detalle del día")).toBeInTheDocument();
    expect(screen.getByText("Adherencia: 100%")).toBeInTheDocument();
    expect(
      screen.getByText("1 tomadas · 0 tardías · 0 omitidas · 0 pendientes"),
    ).toBeInTheDocument();
    expect(screen.getByText(/Tomada/)).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Cerrar detalle del día" }),
    );
    expect(screen.getByText("Últimas tomas")).toBeInTheDocument();
  });
});
