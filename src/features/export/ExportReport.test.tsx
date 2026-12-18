import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ExportReport } from "./ExportReport";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

function mockAndroid() {
  mockInvoke.mockImplementation(
    async (command: string, args?: unknown) => {
      if (command === "platform_info") {
        return {
          isAndroid: true,
          keystoreAvailable: true,
          shareAvailable: true,
        };
      }
      if (command === "export_report_pdf") {
        return {
          path: "/storage/emulated/0/Download/informe.pdf",
          filename: "informe.pdf",
          sizeBytes: 2048,
        };
      }
      if (command === "share_report_pdf") {
        return undefined;
      }
      throw new Error(`comando inesperado ${command}: ${JSON.stringify(args)}`);
    },
  );
}

describe("ExportReport", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("genera el PDF con las secciones y fechas elegidas", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);

    await screen.findByRole("button", { name: "Generar PDF" });
    await user.click(screen.getByRole("button", { name: "Generar PDF" }));

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith(
        "export_report_pdf",
        expect.objectContaining({
          input: expect.objectContaining({
            from: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
            to: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
            sections: {
              medications: true,
              adherence: true,
              measurements: true,
              notes: true,
            },
          }),
        }),
      ),
    );

    expect(
      await screen.findByText(
        "/storage/emulated/0/Download/informe.pdf",
      ),
    ).toBeInTheDocument();
  });

  it("comparte el PDF por el share sheet en Android", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);

    await user.click(
      await screen.findByRole("button", { name: "Generar PDF" }),
    );
    await user.click(
      await screen.findByRole("button", { name: "Compartir PDF" }),
    );

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("share_report_pdf", {
        input: {
          path: "/storage/emulated/0/Download/informe.pdf",
          title: "Informe MisControles",
        },
      }),
    );
    expect(await screen.findByText("PDF compartido.")).toBeInTheDocument();
  });

  it("rechaza generar sin secciones seleccionadas", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);
    const checkboxes = screen.getAllByRole("checkbox");
    for (const checkbox of checkboxes) {
      if ((checkbox as HTMLInputElement).checked) {
        await user.click(checkbox);
      }
    }
    await user.click(screen.getByRole("button", { name: "Generar PDF" }));

    expect(
      await screen.findByText(
        "Seleccioná al menos una sección para incluir.",
      ),
    ).toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "export_report_pdf",
      expect.anything(),
    );
  });
});
