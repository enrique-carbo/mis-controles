import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { NotesPanel } from "./NotesPanel";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("NotesPanel", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("lista y guarda notas con autoría", async () => {
    const user = userEvent.setup();
    let notes = [
      {
        eventId: "n1",
        text: "Primera nota",
        createdAt: "2026-12-19T12:00:00Z",
        recordedBy: "Cuidador",
      },
    ];
    mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
      if (command === "list_notes") return notes;
      if (command === "create_note") {
        const text = (args as { input: { text: string } }).input.text;
        const created = {
          eventId: "n2",
          text,
          createdAt: "2026-12-19T13:00:00Z",
          recordedBy: "Cuidador",
        };
        notes = [created, ...notes];
        return created;
      }
      throw new Error(`comando inesperado: ${command}`);
    });

    render(<NotesPanel />);

    expect(await screen.findByText("Primera nota")).toBeInTheDocument();
    expect(screen.getByText(/Registrado por: Cuidador/)).toBeInTheDocument();

    await user.type(
      screen.getByPlaceholderText("Escribí una observación..."),
      "Nueva observación",
    );
    await user.click(screen.getByRole("button", { name: "Guardar nota" }));

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("create_note", {
        input: { text: "Nueva observación" },
      }),
    );
    expect(await screen.findByText("Nueva observación")).toBeInTheDocument();
    expect(await screen.findByText("Nota guardada.")).toBeInTheDocument();
  });

  it("muestra estado vacío y modo solo lectura para Viewer", async () => {
    mockInvoke.mockResolvedValue([]);

    render(<NotesPanel readOnly />);

    expect(
      await screen.findByText("Todavía no hay notas registradas."),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        "Solo lectura: tu rol permite consultar y exportar, no registrar notas.",
      ),
    ).toBeInTheDocument();
    expect(
      screen.queryByPlaceholderText("Escribí una observación..."),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Guardar nota" }),
    ).not.toBeInTheDocument();
  });
});
