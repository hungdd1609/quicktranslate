import { describe, expect, it, vi, beforeEach, afterEach } from "vitest";
import {
  render,
  screen,
  fireEvent,
  waitFor,
  act,
} from "@testing-library/react";
import { FloatingBar } from "./FloatingBar";
import * as ipc from "../../lib/ipc";
import { DEFAULT_SETTINGS, type AppSettings } from "../../lib/types";

vi.mock("../../lib/ipc", async () => {
  const actual = await vi.importActual<typeof import("../../lib/ipc")>(
    "../../lib/ipc"
  );
  return {
    ...actual,
    getSettings: vi.fn(),
    saveSettings: vi.fn(),
    translatePreview: vi.fn(),
    commitTranslation: vi.fn(),
    cancelSession: vi.fn(),
    saveBarPosition: vi.fn(),
    openSettingsWindow: vi.fn(),
    openAccessibilitySettings: vi.fn(),
    onSessionOpened: vi.fn(),
    onSettingsChanged: vi.fn(),
    onBarMoved: vi.fn(),
  };
});

describe("FloatingBar", () => {
  let sessionOpenedHandler: ((s: AppSettings) => void) | null = null;
  let settingsChangedHandler: ((s: AppSettings) => void) | null = null;

  beforeEach(() => {
    vi.clearAllMocks();
    sessionOpenedHandler = null;
    settingsChangedHandler = null;

    vi.mocked(ipc.getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS });
    vi.mocked(ipc.saveSettings).mockImplementation(async (s) => s);
    vi.mocked(ipc.translatePreview).mockResolvedValue({
      translatedText: "Hello team",
      provider: "Gemini",
      model: "gemini-2.5-flash",
      latencyMs: 95,
    });
    vi.mocked(ipc.commitTranslation).mockResolvedValue({
      pasted: true,
      copiedFallback: false,
      warningMessage: null,
    });
    vi.mocked(ipc.cancelSession).mockResolvedValue();
    vi.mocked(ipc.openSettingsWindow).mockResolvedValue();
    vi.mocked(ipc.openAccessibilitySettings).mockResolvedValue();
    vi.mocked(ipc.onSessionOpened).mockImplementation(async (cb) => {
      sessionOpenedHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onSettingsChanged).mockImplementation(async (cb) => {
      settingsChangedHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onBarMoved).mockResolvedValue(() => {});
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("renders language pickers, swap button, tone pills, and translates after debounce", async () => {
    vi.useFakeTimers();
    render(<FloatingBar />);

    await act(async () => {
      await Promise.resolve();
    });

    const sourceSelect = screen.getByLabelText(
      "Source language"
    ) as HTMLSelectElement;
    const targetSelect = screen.getByLabelText(
      "Target language"
    ) as HTMLSelectElement;
    expect(sourceSelect.value).toBe("Vi");
    expect(targetSelect.value).toBe("En");

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Chào cả nhóm" } });

    expect(ipc.translatePreview).not.toHaveBeenCalled();

    await act(async () => {
      vi.advanceTimersByTime(500);
      await Promise.resolve();
    });

    expect(ipc.translatePreview).toHaveBeenCalledWith({
      text: "Chào cả nhóm",
      sourceLang: "Vi",
      targetLang: "En",
      tone: "Neutral",
    });

    const preview = screen.getByLabelText(
      "Translated preview"
    ) as HTMLTextAreaElement;
    expect(preview.value).toBe("Hello team");
    expect(screen.getByText("95 ms")).toBeInTheDocument();
  });

  it("swaps languages and handles Auto -> Target swap cleanly while refreshing preview", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Xin chào" } });

    const swapBtn = screen.getByLabelText("Swap languages");
    fireEvent.click(swapBtn);

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          sourceLang: "En",
          targetLang: "Vi",
        })
      );
    });

    expect(ipc.translatePreview).toHaveBeenCalledWith(
      expect.objectContaining({
        text: "Xin chào",
        sourceLang: "En",
        targetLang: "Vi",
      })
    );

    // Switch source to Auto, then swap
    fireEvent.change(screen.getByLabelText("Source language"), {
      target: { value: "Auto" },
    });
    await waitFor(() => {
      expect(
        (screen.getByLabelText("Source language") as HTMLSelectElement).value
      ).toBe("Auto");
    });

    fireEvent.click(swapBtn);
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenLastCalledWith(
        expect.objectContaining({
          sourceLang: "Vi",
          targetLang: "En",
        })
      );
    });
  });

  it("prevents identical explicit source and target languages via auto-swap", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.change(screen.getByLabelText("Source language"), {
      target: { value: "En" },
    });

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          sourceLang: "En",
          targetLang: "Vi",
        })
      );
    });
  });

  it("updates tone pill and refreshes preview immediately", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.change(screen.getByLabelText("Source text"), {
      target: { value: "Cảm ơn anh" },
    });

    const formalBtn = screen.getByRole("button", { name: "Formal" });
    fireEvent.click(formalBtn);

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ tone: "Formal" })
      );
      expect(ipc.translatePreview).toHaveBeenCalledWith(
        expect.objectContaining({
          text: "Cảm ơn anh",
          tone: "Formal",
        })
      );
    });
    expect(formalBtn).toHaveAttribute("aria-pressed", "true");
  });

  it("commits manually edited preview on Enter and clears draft on clean paste", async () => {
    vi.useFakeTimers();
    render(<FloatingBar />);
    await act(async () => {
      await Promise.resolve();
    });

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;
    const previewTextarea = screen.getByLabelText(
      "Translated preview"
    ) as HTMLTextAreaElement;

    fireEvent.change(sourceTextarea, { target: { value: "Chào" } });
    await act(async () => {
      vi.advanceTimersByTime(500);
      await Promise.resolve();
    });

    expect(previewTextarea.value).toBe("Hello team");

    // User manually edits preview wording
    fireEvent.change(previewTextarea, { target: { value: "Hi everyone!" } });
    expect(screen.getByText("Edited")).toBeInTheDocument();

    await act(async () => {
      fireEvent.keyDown(sourceTextarea, { key: "Enter" });
      await Promise.resolve();
    });

    expect(ipc.commitTranslation).toHaveBeenCalledWith({
      sourceText: "Chào",
      translatedText: "Hi everyone!",
      sourceLang: "Vi",
      targetLang: "En",
      tone: "Neutral",
    });

    // Draft cleared on clean paste
    expect(sourceTextarea.value).toBe("");
    expect(previewTextarea.value).toBe("");
  });

  it("fetches translation before committing when livePreviewEnabled is false", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...DEFAULT_SETTINGS,
      livePreviewEnabled: false,
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Báo cáo tuần" } });
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });

    await waitFor(() => {
      expect(ipc.translatePreview).toHaveBeenCalledWith({
        text: "Báo cáo tuần",
        sourceLang: "Vi",
        targetLang: "En",
        tone: "Neutral",
      });
      expect(ipc.commitTranslation).toHaveBeenCalledWith({
        sourceText: "Báo cáo tuần",
        translatedText: "Hello team",
        sourceLang: "Vi",
        targetLang: "En",
        tone: "Neutral",
      });
    });
  });

  it("blocks commit and shows inline error when input exceeds maxInputChars", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...DEFAULT_SETTINGS,
      maxInputChars: 10,
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, {
      target: { value: "12345678901" },
    });
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });

    expect(screen.getByRole("alert")).toHaveTextContent("11 / 10");
    expect(ipc.translatePreview).not.toHaveBeenCalled();
    expect(ipc.commitTranslation).not.toHaveBeenCalled();
  });

  it("preserves draft and shows Accessibility + Settings buttons when CommitOutcome returns warningMessage", async () => {
    vi.mocked(ipc.commitTranslation).mockResolvedValue({
      pasted: false,
      copiedFallback: true,
      warningMessage:
        "macOS Accessibility permission required to paste automatically.",
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;
    fireEvent.change(sourceTextarea, { target: { value: "Gửi giúp anh" } });
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });

    await waitFor(() => {
      expect(screen.getByRole("status")).toHaveTextContent(
        "macOS Accessibility permission required"
      );
    });

    expect(sourceTextarea.value).toBe("Gửi giúp anh");

    fireEvent.click(
      screen.getByRole("button", { name: "Grant Accessibility" })
    );
    expect(ipc.openAccessibilitySettings).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(ipc.openSettingsWindow).toHaveBeenCalledTimes(1);
  });

  it("preserves draft and offers Open Settings on auth error", async () => {
    vi.mocked(ipc.translatePreview).mockRejectedValue({
      code: "AUTH_FAILED",
      message: "Invalid Gemini API key.",
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;
    fireEvent.change(sourceTextarea, { target: { value: "Xin chào" } });
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(
        "Invalid Gemini API key."
      );
    });
    expect(sourceTextarea.value).toBe("Xin chào");

    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(ipc.openSettingsWindow).toHaveBeenCalledTimes(1);
  });

  it("cancels session on Esc and resets state on qt://session-opened", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.onSessionOpened).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;
    fireEvent.change(sourceTextarea, { target: { value: "Draft text" } });

    fireEvent.keyDown(sourceTextarea, { key: "Escape" });
    expect(ipc.cancelSession).toHaveBeenCalledTimes(1);

    act(() => {
      sessionOpenedHandler?.({
        ...DEFAULT_SETTINGS,
        targetLang: "Pt",
      });
    });

    expect(sourceTextarea.value).toBe("");
    expect(
      (screen.getByLabelText("Target language") as HTMLSelectElement).value
    ).toBe("Pt");

    act(() => {
      settingsChangedHandler?.({
        ...DEFAULT_SETTINGS,
        tone: "Casual",
      });
    });

    expect(screen.getByRole("button", { name: "Casual" })).toHaveAttribute(
      "aria-pressed",
      "true"
    );
  });

  it("copies preview text via Copy button", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, {
      clipboard: { writeText },
    });

    vi.useFakeTimers();
    render(<FloatingBar />);
    await act(async () => {
      await Promise.resolve();
    });

    fireEvent.change(screen.getByLabelText("Source text"), {
      target: { value: "Xin chào" },
    });
    await act(async () => {
      vi.advanceTimersByTime(500);
      await Promise.resolve();
    });

    const copyBtn = screen.getByLabelText("Copy translation");
    await act(async () => {
      fireEvent.click(copyBtn);
      await Promise.resolve();
    });

    expect(writeText).toHaveBeenCalledWith("Hello team");
    expect(copyBtn).toHaveTextContent("Copied");
  });
});
