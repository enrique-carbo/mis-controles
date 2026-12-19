import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { QuickMoodCard } from "./QuickMoodCard";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("QuickMoodCard", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("registra el ánimo elegido en un toque con su snapshot", async () => {
    mockInvoke.mockResolvedValue({ created: 1 });
    const user = userEvent.setup();

    render(<QuickMoodCard />);

    expect(screen.getByText("Registro rápido de ánimo")).toBeInTheDocument();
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
    expect(await screen.findByText("Ánimo registrado.")).toBeInTheDocument();
  });

  it("deshabilita el registro en modo solo lectura", async () => {
    const user = userEvent.setup();

    render(<QuickMoodCard readOnly />);

    expect(
      screen.getByText(
        "Solo lectura: tu rol no permite registrar ánimo.",
      ),
    ).toBeInTheDocument();
    for (const value of [1, 2, 3, 4, 5]) {
      expect(
        screen.getByRole("button", { name: `Ánimo ${value} de 5` }),
      ).toBeDisabled();
    }
    await user.click(screen.getByRole("button", { name: "Ánimo 3 de 5" }));
    expect(mockInvoke).not.toHaveBeenCalled();
  });
});
