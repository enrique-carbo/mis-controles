import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { MemberDto, SessionInfo } from "@/types";
import { MembersPanel } from "./MembersPanel";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

const adminSession: SessionInfo = {
  profileId: "p1",
  displayName: "Mi historia",
  timezone: "UTC",
  sex: null,
  birthDate: null,
  memberId: "m-admin",
  memberName: "Admin",
  role: "admin",
};

const baseMembers: MemberDto[] = [
  {
    id: "m-admin",
    displayName: "Admin",
    role: "admin",
    revokedAt: null,
    createdAt: "2026-12-18T00:00:00Z",
  },
  {
    id: "m-editor",
    displayName: "Cuidadora",
    role: "editor",
    revokedAt: null,
    createdAt: "2026-12-18T00:00:00Z",
  },
];

describe("MembersPanel", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("crea un miembro, cambia el rol y guarda la política biométrica", async () => {
    const user = userEvent.setup();
    let members = [...baseMembers];
    let policy = "admin_only";

    mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
      const input = (args ?? {}) as Record<string, unknown>;
      switch (command) {
        case "list_members":
          return members;
        case "get_biometric_policy":
          return policy;
        case "create_member": {
          const created: MemberDto = {
            id: "m-new",
            displayName: String(input.displayName),
            role: input.role as MemberDto["role"],
            revokedAt: null,
            createdAt: "2026-12-18T00:00:00Z",
          };
          members = [...members, created];
          return created;
        }
        case "update_member_role":
          return { ...baseMembers[1], role: input.role as MemberDto["role"] };
        case "set_biometric_policy":
          policy = String(input.policy);
          return policy;
        default:
          throw new Error(`comando inesperado: ${command}`);
      }
    });

    render(<MembersPanel session={adminSession} />);

    expect(await screen.findByText("Cuidadora")).toBeInTheDocument();
    expect(screen.getAllByText("Admin").length).toBeGreaterThan(0);

    await user.type(screen.getByLabelText("Nombre"), "Papá");
    await user.type(
      screen.getByLabelText("PIN (mínimo 6 caracteres)"),
      "654321",
    );
    await user.click(screen.getByRole("button", { name: "Agregar miembro" }));

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("create_member", {
        displayName: "Papá",
        role: "editor",
        pin: "654321",
      }),
    );

    await user.selectOptions(
      screen.getByLabelText("Rol de Cuidadora"),
      "viewer",
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("update_member_role", {
        memberId: "m-editor",
        role: "viewer",
      }),
    );

    await user.selectOptions(
      screen.getByLabelText("Política de desbloqueo biométrico"),
      "disabled",
    );
    await user.click(
      screen.getByRole("button", { name: "Guardar política" }),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("set_biometric_policy", {
        policy: "disabled",
      }),
    );
  });
});
