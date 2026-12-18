import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { DailyLogger } from "./DailyLogger";

describe("DailyLogger", () => {
  it("envía la medición compuesta con su snapshot", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(undefined);

    render(<DailyLogger onSubmit={onSubmit} />);

    await user.type(screen.getByLabelText(/Sistólica/), "120");
    await user.type(screen.getByLabelText(/Diastólica/), "80");
    await user.type(
      screen.getByLabelText("Notas adicionales (opcional)"),
      "en reposo",
    );
    await user.click(
      screen.getByRole("button", { name: "Guardar Registro" }),
    );

    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));

    const input = onSubmit.mock.calls[0][0];
    expect(input.note).toBe("en reposo");
    expect(input.entries).toHaveLength(1);
    expect(input.entries[0]).toMatchObject({
      variableId: "blood_pressure",
      values: { sys: 120, dia: 80 },
      snapshot: {
        variableId: "blood_pressure",
        label: "Presión Arterial",
        inputType: "composite",
      },
    });
    expect(input.entries[0].snapshot.subFields).toHaveLength(2);
    expect(Number.isNaN(Date.parse(input.measuredAt))).toBe(false);
  });

  it("muestra error si no se ingresó ningún dato", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn();

    render(<DailyLogger onSubmit={onSubmit} />);
    await user.click(
      screen.getByRole("button", { name: "Guardar Registro" }),
    );

    expect(
      await screen.findByText("Ingresá al menos un dato antes de guardar."),
    ).toBeInTheDocument();
    expect(onSubmit).not.toHaveBeenCalled();
  });
});
