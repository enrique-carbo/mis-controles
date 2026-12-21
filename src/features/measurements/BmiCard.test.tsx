import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SessionInfo } from "@/types";
import { BmiCard } from "./BmiCard";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

const session: SessionInfo = {
  profileId: "p1",
  displayName: "Mi historia",
  timezone: "UTC",
  sex: "female",
  birthDate: null,
  memberId: "m1",
  memberName: "Admin",
  role: "admin",
};

function measurement(variableId: string, value: number) {
  return {
    eventId: `evt-${variableId}`,
    variableId,
    values: { value },
    measuredAt: "2026-12-19T12:00:00Z",
  };
}

describe("BmiCard", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("muestra la altura cargada como constante y permite editarla", async () => {
    const user = userEvent.setup();
    let height = 170;
    const logged: unknown[] = [];
    mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
      const input = args as { variableId?: string; input?: unknown };
      if (command === "list_measurements") {
        if (input.variableId === "weight") return [measurement("weight", 70)];
        if (input.variableId === "height") return [measurement("height", height)];
        if (input.variableId === "waist_circumference") {
          return [measurement("waist_circumference", 80)];
        }
      }
      if (command === "log_measurements") {
        logged.push(input.input);
        const payload = input.input as {
          entries: Array<{ variableId: string; values: { value: number } }>;
        };
        const heightEntry = payload.entries.find(
          (entry) => entry.variableId === "height",
        );
        if (heightEntry) height = heightEntry.values.value;
        return { created: payload.entries.length };
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<BmiCard session={session} />);

    expect(await screen.findByText("170 cm")).toBeInTheDocument();
    expect(screen.queryByLabelText("Altura")).not.toBeInTheDocument();
    expect(
      screen.getByText("La altura se carga una sola vez. Podés corregirla si hace falta."),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Editar altura" }));
    const heightInput = screen.getByLabelText("Altura");
    expect(heightInput).toHaveValue(170);
    await user.clear(heightInput);
    await user.type(heightInput, "172");
    await user.click(screen.getByRole("button", { name: "Guardar medidas" }));

    await waitFor(() => expect(logged).toHaveLength(1));
    expect(logged[0]).toMatchObject({
      entries: [
        expect.objectContaining({
          variableId: "height",
          values: { value: 172 },
        }),
      ],
    });
    expect(await screen.findByText("172 cm")).toBeInTheDocument();
    expect(screen.queryByLabelText("Altura")).not.toBeInTheDocument();
  });
});
