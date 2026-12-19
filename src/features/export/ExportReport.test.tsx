import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ExportReport } from "./ExportReport";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

const exported = {
  pdf: {
    path: "/storage/emulated/0/Download/informe.pdf",
    filename: "informe.pdf",
    sizeBytes: 2048,
  },
  markdown: {
    path: "/storage/emulated/0/Download/informe.md",
    filename: "informe.md",
    sizeBytes: 512,
  },
};

function mockAndroid() {
  mockInvoke.mockImplementation(
    async (command: string, args?: unknown) => {
      if (command === "platform_info") {
        return {
          isAndroid: true,
          keystoreAvailable: true,
          shareAvailable: true,
          biometricUnlockPolicy: "admin_only",
        };
      }
      if (command === "export_report") {
        return exported;
      }
      if (command === "share_report_file") {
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

  it("genera PDF y Markdown con las secciones, fechas e idioma elegidos", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);

    await screen.findByRole("button", { name: "Generar PDF y Markdown" });
    await user.click(
      screen.getByRole("button", { name: "Generar PDF y Markdown" }),
    );

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith(
        "export_report",
        expect.objectContaining({
          input: expect.objectContaining({
            from: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
            to: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/),
            language: "es",
            sections: {
              medications: true,
              adherence: true,
              measurements: true,
              trends: true,
              notes: true,
            },
          }),
        }),
      ),
    );

    expect(
      await screen.findByText("/storage/emulated/0/Download/informe.pdf"),
    ).toBeInTheDocument();
    expect(
      screen.getByText("/storage/emulated/0/Download/informe.md"),
    ).toBeInTheDocument();
  });

  it("permite elegir un idioma de informe distinto al de la UI", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);

    await user.selectOptions(
      screen.getByLabelText("Idioma del informe"),
      "en",
    );
    // La UI sigue en español.
    expect(screen.getByText("Informe para el médico")).toBeInTheDocument();
    await user.click(
      screen.getByRole("button", { name: "Generar PDF y Markdown" }),
    );

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith(
        "export_report",
        expect.objectContaining({
          input: expect.objectContaining({ language: "en" }),
        }),
      ),
    );
  });

  it("permite enviar sin la sección de gráficos de tendencia", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);
    await user.click(
      screen.getByLabelText("Gráficos de tendencia"),
    );
    await user.click(
      screen.getByRole("button", { name: "Generar PDF y Markdown" }),
    );

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith(
        "export_report",
        expect.objectContaining({
          input: expect.objectContaining({
            sections: expect.objectContaining({ trends: false }),
          }),
        }),
      ),
    );
  });

  it("comparte PDF y Markdown por el share sheet en Android", async () => {
    mockAndroid();
    const user = userEvent.setup();

    render(<ExportReport />);

    await user.click(
      await screen.findByRole("button", { name: "Generar PDF y Markdown" }),
    );
    await user.click(
      await screen.findByRole("button", { name: "Compartir PDF" }),
    );

    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("share_report_file", {
        input: {
          path: exported.pdf.path,
          mimeType: "application/pdf",
          title: "Informe MisControles",
        },
      }),
    );
    expect(await screen.findByText("PDF compartido.")).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: "Compartir Markdown" }),
    );
    await waitFor(() =>
      expect(mockInvoke).toHaveBeenCalledWith("share_report_file", {
        input: {
          path: exported.markdown.path,
          mimeType: "text/markdown",
          title: "Informe MisControles",
        },
      }),
    );
    expect(await screen.findByText("Markdown compartido.")).toBeInTheDocument();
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
    await user.click(
      screen.getByRole("button", { name: "Generar PDF y Markdown" }),
    );

    expect(
      await screen.findByText(
        "Seleccioná al menos una sección para incluir.",
      ),
    ).toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith(
      "export_report",
      expect.anything(),
    );
  });
});
