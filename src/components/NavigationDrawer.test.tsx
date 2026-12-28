import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { SessionInfo } from "@/types";
import { NavigationDrawer } from "./NavigationDrawer";

const session: SessionInfo = {
  profileId: "p1",
  displayName: "Mi historia",
  timezone: "UTC",
  sex: null,
  birthDate: null,
  memberId: "m1",
  memberName: "Admin",
  role: "admin",
};

describe("NavigationDrawer", () => {
  it("muestra todas las secciones y navega a Notas e Informe", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const onClose = vi.fn();

    render(
      <NavigationDrawer
        open
        activeTab="today"
        session={session}
        onSelect={onSelect}
        onClose={onClose}
        onLock={() => undefined}
      />,
    );

    expect(screen.getByRole("button", { name: "Notas" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Informe" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Antropometría" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Datos del paciente" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Medicamentos" }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Notas" }));
    expect(onSelect).toHaveBeenCalledWith("notes");
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Informe" }));
    expect(onSelect).toHaveBeenCalledWith("report");
  });


  it("oculta Informe y Datos del paciente para un Editor", () => {
    render(
      <NavigationDrawer
        open
        activeTab="today"
        session={{ ...session, role: "editor", memberName: "Cuidador" }}
        onSelect={() => undefined}
        onClose={() => undefined}
        onLock={() => undefined}
      />,
    );

    expect(screen.getByRole("button", { name: "Notas" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Antropometría" }),
    ).toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Informe" }),
    ).not.toBeInTheDocument();
    expect(
      screen.queryByRole("button", { name: "Datos del paciente" }),
    ).not.toBeInTheDocument();
  });

  it("se cierra con Escape y con el botón de cerrar", async () => {
    const user = userEvent.setup();
    const onClose = vi.fn();
    render(
      <NavigationDrawer
        open
        activeTab="today"
        session={session}
        onSelect={() => undefined}
        onClose={onClose}
        onLock={() => undefined}
      />,
    );

    const dialog = screen.getByRole("dialog");
    expect(dialog.querySelector("aside")?.className).toContain(
      "env(safe-area-inset-bottom)",
    );

    fireEvent.keyDown(document, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);

    await user.click(screen.getByRole("button", { name: "Cerrar menú" }));
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("no renderiza nada cuando está cerrado", () => {
    render(
      <NavigationDrawer
        open={false}
        activeTab="today"
        session={session}
        onSelect={() => undefined}
        onClose={() => undefined}
        onLock={() => undefined}
      />,
    );
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
