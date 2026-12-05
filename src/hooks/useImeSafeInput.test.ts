import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, act } from "@testing-library/react";
import { createElement, useState } from "react";
import { useImeSafeInput } from "./useImeSafeInput";

interface HarnessProps {
  initialValue?: string;
  livePreviewEnabled?: boolean;
  debounceMs?: number;
  onDebouncedChange: (value: string) => void;
  onCommit: () => void;
  onCancel: () => void;
}

function TestHarness({
  initialValue = "",
  livePreviewEnabled = true,
  debounceMs = 500,
  onDebouncedChange,
  onCommit,
  onCancel,
}: HarnessProps) {
  const [value, setValue] = useState(initialValue);
  const ime = useImeSafeInput({
    value,
    onValueChange: setValue,
    onDebouncedChange,
    onCommit,
    onCancel,
    livePreviewEnabled,
    debounceMs,
  });

  return createElement(
    "div",
    null,
    createElement(
      "span",
      { "data-testid": "composing-flag" },
      String(ime.isComposing)
    ),
    createElement("textarea", {
      "aria-label": "ime-input",
      value,
      onChange: ime.handleChange,
      onCompositionStart: ime.handleCompositionStart,
      onCompositionEnd: ime.handleCompositionEnd,
      onKeyDown: ime.handleKeyDown,
    })
  );
}

describe("useImeSafeInput", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("debounces normal typing and calls onDebouncedChange after debounceMs", () => {
    const onDebouncedChange = vi.fn();
    const onCommit = vi.fn();
    const onCancel = vi.fn();

    render(
      createElement(TestHarness, {
        debounceMs: 500,
        onDebouncedChange,
        onCommit,
        onCancel,
      })
    );

    const textarea = screen.getByLabelText("ime-input");
    fireEvent.change(textarea, { target: { value: "Xin chao" } });

    act(() => {
      vi.advanceTimersByTime(499);
    });
    expect(onDebouncedChange).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(onDebouncedChange).toHaveBeenCalledTimes(1);
    expect(onDebouncedChange).toHaveBeenCalledWith("Xin chao");
  });

  it("never fires debounce or Enter commit during active Vietnamese IME composition", () => {
    const onDebouncedChange = vi.fn();
    const onCommit = vi.fn();
    const onCancel = vi.fn();

    render(
      createElement(TestHarness, {
        debounceMs: 500,
        onDebouncedChange,
        onCommit,
        onCancel,
      })
    );

    const textarea = screen.getByLabelText("ime-input") as HTMLTextAreaElement;

    fireEvent.compositionStart(textarea);
    expect(screen.getByTestId("composing-flag").textContent).toBe("true");

    fireEvent.change(textarea, { target: { value: "tieeng" } });
    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(onDebouncedChange).not.toHaveBeenCalled();

    // Pressing Enter while composing confirms IME syllable, must NOT commit
    fireEvent.keyDown(textarea, { key: "Enter" });
    expect(onCommit).not.toHaveBeenCalled();

    // Pressing Escape while composing cancels IME, must NOT close bar
    fireEvent.keyDown(textarea, { key: "Escape" });
    expect(onCancel).not.toHaveBeenCalled();

    // Finish composition with composed Vietnamese text
    fireEvent.change(textarea, { target: { value: "tiếng" } });
    fireEvent.compositionEnd(textarea, { target: { value: "tiếng" } });
    expect(screen.getByTestId("composing-flag").textContent).toBe("false");

    act(() => {
      vi.advanceTimersByTime(500);
    });
    expect(onDebouncedChange).toHaveBeenCalledTimes(1);
    expect(onDebouncedChange).toHaveBeenCalledWith("tiếng");
  });

  it("blocks Enter commit when nativeEvent.isComposing or keyCode 229 is set", () => {
    const onDebouncedChange = vi.fn();
    const onCommit = vi.fn();
    const onCancel = vi.fn();

    render(
      createElement(TestHarness, {
        onDebouncedChange,
        onCommit,
        onCancel,
      })
    );

    const textarea = screen.getByLabelText("ime-input");

    // Simulate keyCode 229 (standard IME keyDown on Windows/Chromium)
    fireEvent.keyDown(textarea, { key: "Enter", keyCode: 229 });
    expect(onCommit).not.toHaveBeenCalled();

    // Simulate nativeEvent.isComposing = true
    const nativeComposingEvent = new KeyboardEvent("keydown", {
      key: "Enter",
      bubbles: true,
    });
    Object.defineProperty(nativeComposingEvent, "isComposing", { value: true });
    textarea.dispatchEvent(nativeComposingEvent);
    expect(onCommit).not.toHaveBeenCalled();
  });

  it("commits on Enter (without Shift) and allows Shift+Enter newline", () => {
    const onDebouncedChange = vi.fn();
    const onCommit = vi.fn();
    const onCancel = vi.fn();

    render(
      createElement(TestHarness, {
        onDebouncedChange,
        onCommit,
        onCancel,
      })
    );

    const textarea = screen.getByLabelText("ime-input");
    fireEvent.change(textarea, { target: { value: "Hello" } });

    // Shift+Enter should NOT trigger commit
    fireEvent.keyDown(textarea, { key: "Enter", shiftKey: true });
    expect(onCommit).not.toHaveBeenCalled();

    // Plain Enter triggers commit and cancels pending debounce
    fireEvent.keyDown(textarea, { key: "Enter", shiftKey: false });
    expect(onCommit).toHaveBeenCalledTimes(1);

    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(onDebouncedChange).not.toHaveBeenCalled();
  });

  it("calls onCancel on Escape when not composing and cancels pending debounce", () => {
    const onDebouncedChange = vi.fn();
    const onCommit = vi.fn();
    const onCancel = vi.fn();

    render(
      createElement(TestHarness, {
        onDebouncedChange,
        onCommit,
        onCancel,
      })
    );

    const textarea = screen.getByLabelText("ime-input");
    fireEvent.change(textarea, { target: { value: "Draft" } });
    fireEvent.keyDown(textarea, { key: "Escape" });

    expect(onCancel).toHaveBeenCalledTimes(1);
    act(() => {
      vi.advanceTimersByTime(600);
    });
    expect(onDebouncedChange).not.toHaveBeenCalled();
  });

  it("does not schedule debounced callback when livePreviewEnabled is false", () => {
    const onDebouncedChange = vi.fn();
    const onCommit = vi.fn();
    const onCancel = vi.fn();

    render(
      createElement(TestHarness, {
        livePreviewEnabled: false,
        onDebouncedChange,
        onCommit,
        onCancel,
      })
    );

    const textarea = screen.getByLabelText("ime-input");
    fireEvent.change(textarea, { target: { value: "No live preview" } });

    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(onDebouncedChange).not.toHaveBeenCalled();
  });
});
