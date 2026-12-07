import { describe, expect, it, vi } from "vitest";
import { render, screen, fireEvent } from "@testing-library/react";
import { LanguagePicker } from "./LanguagePicker";
import { DEFAULT_RECENT_LANGUAGES } from "../lib/languages";

describe("LanguagePicker", () => {
  it("filters by English name, native name, and Vietnamese keyword", () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();

    render(
      <LanguagePicker
        mode="target"
        selectedCode="en"
        recentCodes={DEFAULT_RECENT_LANGUAGES}
        onSelect={onSelect}
        onClose={onClose}
      />
    );

    const searchInput = screen.getByLabelText("Search languages");

    // Search by English name
    fireEvent.change(searchInput, { target: { value: "Japanese" } });
    const jaOption = screen.getByRole("option", { name: /Japanese/i });
    expect(jaOption).toBeInTheDocument();
    fireEvent.click(jaOption);
    expect(onSelect).toHaveBeenCalledWith("ja");

    // Search by native name
    fireEvent.change(searchInput, { target: { value: "한국어" } });
    const koOption = screen.getByRole("option", { name: /Korean/i });
    expect(koOption).toBeInTheDocument();
    fireEvent.click(koOption);
    expect(onSelect).toHaveBeenCalledWith("ko");

    // Search by Vietnamese keyword ("trung quoc")
    fireEvent.change(searchInput, { target: { value: "trung quoc" } });
    const zhOption = screen.getByRole("option", {
      name: /Chinese \(Simplified\)/i,
    });
    expect(zhOption).toBeInTheDocument();
    fireEvent.click(zhOption);
    expect(onSelect).toHaveBeenCalledWith("zh-CN");
  });

  it("includes Auto Detect only in source mode and renders Recent chips", () => {
    const { rerender } = render(
      <LanguagePicker
        mode="source"
        selectedCode="auto"
        recentCodes={["vi", "en", "ja"]}
        onSelect={vi.fn()}
        onClose={vi.fn()}
      />
    );

    expect(
      screen.getByRole("button", { name: "Auto Detect" })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("option", { name: /Detect language/i })
    ).toHaveAttribute("aria-selected", "true");

    rerender(
      <LanguagePicker
        mode="target"
        selectedCode="en"
        recentCodes={["vi", "en", "ja"]}
        onSelect={vi.fn()}
        onClose={vi.fn()}
      />
    );

    expect(
      screen.queryByRole("button", { name: "Auto Detect" })
    ).not.toBeInTheDocument();
    expect(
      screen.getByRole("option", { name: /English/i })
    ).toHaveAttribute("aria-selected", "true");
  });

  it("selects first match on Enter and stops Escape propagation on close", () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();
    const parentKeyDown = vi.fn();

    render(
      <div onKeyDown={parentKeyDown}>
        <LanguagePicker
          mode="target"
          selectedCode="en"
          recentCodes={DEFAULT_RECENT_LANGUAGES}
          onSelect={onSelect}
          onClose={onClose}
        />
      </div>
    );

    const searchInput = screen.getByLabelText("Search languages");
    fireEvent.change(searchInput, { target: { value: "nhat ban" } });
    fireEvent.keyDown(searchInput, { key: "Enter" });
    expect(onSelect).toHaveBeenCalledWith("ja");

    fireEvent.keyDown(searchInput, { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(parentKeyDown).not.toHaveBeenCalled();

    // Clear button restores popular chips
    fireEvent.click(screen.getByLabelText("Clear language search"));
    expect((searchInput as HTMLInputElement).value).toBe("");
    expect(screen.getByLabelText("Popular languages")).toBeInTheDocument();
  });
});
