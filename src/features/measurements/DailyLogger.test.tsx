import { fireEvent, render, screen, waitFor } from "@testing-library/react";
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

  it("registra variables numéricas y de rango nuevas", async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn().mockResolvedValue(undefined);

    render(<DailyLogger onSubmit={onSubmit} />);

    await user.type(screen.getByLabelText("Temperatura"), "37.2");
    await user.type(screen.getByLabelText("Frecuencia Respiratoria"), "18");
    fireEvent.change(screen.getByLabelText("Dolor"), {
      target: { value: "7" },
    });
    fireEvent.change(screen.getByLabelText("Ánimo"), {
      target: { value: "4" },
    });
    await user.click(
      screen.getByRole("button", { name: "Guardar Registro" }),
    );

    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));

    const entries = onSubmit.mock.calls[0][0].entries;
    expect(entries).toHaveLength(4);
    const byVariable = Object.fromEntries(
      entries.map((entry: { variableId: string }) => [
        entry.variableId,
        entry,
      ]),
    );
    expect(byVariable.temperature).toMatchObject({
      values: { value: 37.2 },
      snapshot: {
        labelKey: "variables.temperature.label",
        label: "Temperatura",
        unit: "°C",
        inputType: "number",
      },
    });
    expect(byVariable.respiratory_rate).toMatchObject({
      values: { value: 18 },
      snapshot: { label: "Frecuencia Respiratoria", unit: "rpm" },
    });
    expect(byVariable.pain).toMatchObject({
      values: { value: 7 },
      snapshot: {
        labelKey: "variables.pain.label",
        label: "Dolor",
        unit: "/10",
        inputType: "range",
      },
    });
    expect(byVariable.mood).toMatchObject({
      values: { value: 4 },
      snapshot: {
        labelKey: "variables.mood.label",
        label: "Ánimo",
        unit: "/5",
        inputType: "range",
      },
    });
  });

  it("agrupa las variables en las cuatro categorías clínicas", () => {
    render(<DailyLogger onSubmit={vi.fn()} />);

    expect(
      screen.getByRole("button", { name: /Signos vitales/ }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Antropométricas/ }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Metabólicas/ }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Subjetivas/ }),
    ).toBeInTheDocument();
    expect(screen.queryByText(/Cardiología/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Neumonología/)).not.toBeInTheDocument();
    // La altura es constante: se edita desde Antropometría, no se carga acá.
    expect(screen.queryByText("Altura")).not.toBeInTheDocument();
  });
});
