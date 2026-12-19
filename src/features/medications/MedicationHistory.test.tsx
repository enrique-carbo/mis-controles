import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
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
  });
});
