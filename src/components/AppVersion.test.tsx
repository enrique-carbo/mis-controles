import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { AppVersion } from "./AppVersion";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
}));

const mockInvoke = vi.mocked(invoke);

describe("AppVersion", () => {
  beforeEach(() => {
    mockInvoke.mockReset();
  });

  it("muestra la versión que informa el backend", async () => {
    mockInvoke.mockResolvedValue("0.1.0");

    render(<AppVersion />);

    const label = await screen.findByText("v0.1.0");
    expect(label).toHaveAttribute("title", "Versión 0.1.0");
    expect(mockInvoke).toHaveBeenCalledWith("app_version", undefined);
  });

  it("no rompe la UI si el backend no responde", async () => {
    mockInvoke.mockRejectedValue(new Error("sin versión"));

    const { container } = render(<AppVersion />);
    await Promise.resolve();
    expect(container).toBeEmptyDOMElement();
  });
});
