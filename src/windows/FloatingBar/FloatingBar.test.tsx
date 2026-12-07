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
import * as offlineEngine from "../../lib/offlineEngine";
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type SessionOpenedPayload,
} from "../../lib/types";

vi.mock("../../lib/ipc", async () => {
  const actual = await vi.importActual<typeof import("../../lib/ipc")>(
    "../../lib/ipc"
  );
  return {
    ...actual,
    getSettings: vi.fn(),
    saveSettings: vi.fn(),
    setAutoIntercept: vi.fn(),
    translatePreview: vi.fn(),
    commitTranslation: vi.fn(),
    cancelSession: vi.fn(),
    saveBarPosition: vi.fn(),
    openSettingsWindow: vi.fn(),
    openAccessibilitySettings: vi.fn(),
    setFloatingBarExpanded: vi.fn(),
    listOfflinePacks: vi.fn(),
    onSessionOpened: vi.fn(),
    onAppendCapturedText: vi.fn(),
    onSettingsChanged: vi.fn(),
    onBarMoved: vi.fn(),
    onOfflinePacksChanged: vi.fn(),
    onOfflineDownloadProgress: vi.fn(),
  };
});

vi.mock("../../lib/offlineEngine", () => ({
  translateOffline: vi.fn(),
  clearOfflinePipelineCache: vi.fn(),
}));

describe("FloatingBar", () => {
  let sessionOpenedHandler:
    | ((payload: SessionOpenedPayload) => void)
    | null = null;
  let appendCapturedTextHandler: ((chunk: string) => void) | null = null;
  let settingsChangedHandler: ((s: AppSettings) => void) | null = null;
  let barMovedHandler: ((pos: { x: number; y: number }) => void) | null = null;

  beforeEach(() => {
    vi.clearAllMocks();
    sessionOpenedHandler = null;
    appendCapturedTextHandler = null;
    settingsChangedHandler = null;
    barMovedHandler = null;

    vi.mocked(ipc.getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS });
    vi.mocked(ipc.saveSettings).mockImplementation(async (s) => s);
    vi.mocked(ipc.setAutoIntercept).mockImplementation(async (enabled) => ({
      ...DEFAULT_SETTINGS,
      autoInterceptEnabled: enabled,
    }));
    vi.mocked(ipc.translatePreview).mockResolvedValue({
      translatedText: "Hello team",
      provider: "GoogleFree",
      model: "google-translate-free",
      latencyMs: 95,
    });
    vi.mocked(ipc.commitTranslation).mockResolvedValue({
      pasted: true,
      copiedFallback: false,
      warningMessage: null,
    });
    vi.mocked(ipc.cancelSession).mockResolvedValue();
    vi.mocked(ipc.saveBarPosition).mockResolvedValue();
    vi.mocked(ipc.openSettingsWindow).mockResolvedValue();
    vi.mocked(ipc.openAccessibilitySettings).mockResolvedValue();
    vi.mocked(ipc.setFloatingBarExpanded).mockResolvedValue();
    vi.mocked(ipc.onSessionOpened).mockImplementation(async (cb) => {
      sessionOpenedHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onAppendCapturedText).mockImplementation(async (cb) => {
      appendCapturedTextHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onSettingsChanged).mockImplementation(async (cb) => {
      settingsChangedHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onBarMoved).mockImplementation(async (cb) => {
      barMovedHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([]);
    vi.mocked(ipc.onOfflinePacksChanged).mockResolvedValue(() => {});
    vi.mocked(ipc.onOfflineDownloadProgress).mockResolvedValue(() => {});
    vi.mocked(offlineEngine.translateOffline).mockResolvedValue({
      translatedText: "Offline hello",
      provider: "Offline",
      model: "opus-mt-vi-en",
      latencyMs: 32,
      usedOfflineFallback: true,
    });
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

    const sourceTrigger = screen.getByLabelText("Source language");
    const targetTrigger = screen.getByLabelText("Target language");
    expect(sourceTrigger).toHaveTextContent("Vietnamese");
    expect(targetTrigger).toHaveTextContent("English");

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Chào cả nhóm" } });

    expect(ipc.translatePreview).not.toHaveBeenCalled();

    await act(async () => {
      vi.advanceTimersByTime(500);
      await Promise.resolve();
    });

    expect(ipc.translatePreview).toHaveBeenCalledWith({
      text: "Chào cả nhóm",
      sourceLang: "vi",
      targetLang: "en",
      tone: "Neutral",
    });

    const preview = screen.getByLabelText(
      "Translated preview"
    ) as HTMLTextAreaElement;
    expect(preview.value).toBe("Hello team");
    expect(screen.getByText("95 ms")).toBeInTheDocument();
  });

  it("swaps languages and handles auto -> target swap cleanly while refreshing preview", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Xin chào" } });

    const swapBtn = screen.getByLabelText("Swap languages");
    fireEvent.click(swapBtn);

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          sourceLang: "en",
          targetLang: "vi",
        })
      );
    });

    expect(ipc.translatePreview).toHaveBeenCalledWith(
      expect.objectContaining({
        text: "Xin chào",
        sourceLang: "en",
        targetLang: "vi",
      })
    );

    // Switch source to Auto Detect via LanguagePicker, then swap
    fireEvent.click(screen.getByLabelText("Source language"));
    fireEvent.click(screen.getByRole("button", { name: "Auto Detect" }));

    await waitFor(() => {
      expect(screen.getByLabelText("Source language")).toHaveTextContent(
        "Auto Detect"
      );
    });

    fireEvent.click(swapBtn);
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenLastCalledWith(
        expect.objectContaining({
          sourceLang: "vi",
          targetLang: "en",
        })
      );
    });
  });

  it("prevents identical explicit source and target languages via auto-swap", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByLabelText("Source language"));
    fireEvent.click(screen.getByRole("option", { name: /English/i }));

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          sourceLang: "en",
          targetLang: "vi",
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
      sourceLang: "vi",
      targetLang: "en",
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
        sourceLang: "vi",
        targetLang: "en",
        tone: "Neutral",
      });
      expect(ipc.commitTranslation).toHaveBeenCalledWith({
        sourceText: "Báo cáo tuần",
        translatedText: "Hello team",
        sourceLang: "vi",
        targetLang: "en",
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
    expect(ipc.openSettingsWindow).toHaveBeenCalledWith("permissions");

    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(ipc.openSettingsWindow).toHaveBeenLastCalledWith("permissions");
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
    expect(ipc.openSettingsWindow).toHaveBeenCalledWith("provider");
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
        settings: {
          ...DEFAULT_SETTINGS,
          targetLang: "pt",
        },
        initialText: "",
      });
    });

    expect(sourceTextarea.value).toBe("");
    expect(screen.getByLabelText("Target language")).toHaveTextContent(
      "Portuguese"
    );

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

  it("BUG-02: ignores programmatic onBarMoved events and saves only after user drags header", async () => {
    vi.useFakeTimers();
    render(<FloatingBar />);
    await act(async () => {
      await Promise.resolve();
    });

    // Programmatic position update (e.g., Rust set_position on hotkey open)
    act(() => {
      barMovedHandler?.({ x: 400, y: 600 });
      vi.advanceTimersByTime(500);
    });
    expect(ipc.saveBarPosition).not.toHaveBeenCalled();

    // User initiates drag on the drag handle in header
    const dragHandle = screen.getByTitle("Drag bar");
    fireEvent.mouseDown(dragHandle);
    act(() => {
      barMovedHandler?.({ x: 520, y: 640 });
      vi.advanceTimersByTime(250);
    });
    expect(ipc.saveBarPosition).toHaveBeenCalledTimes(1);
    expect(ipc.saveBarPosition).toHaveBeenCalledWith({ x: 520, y: 640 });
  });

  it("BUG-06: clears stale edited preview on language/tone change when livePreviewEnabled is false", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...DEFAULT_SETTINGS,
      livePreviewEnabled: false,
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    const previewTextarea = screen.getByLabelText(
      "Translated preview"
    ) as HTMLTextAreaElement;

    fireEvent.change(sourceTextarea, { target: { value: "Chào" } });
    fireEvent.change(previewTextarea, { target: { value: "Old manual edit" } });
    expect(previewTextarea.value).toBe("Old manual edit");

    // Change target language via LanguagePicker while livePreviewEnabled === false
    fireEvent.click(screen.getByLabelText("Target language"));
    fireEvent.click(screen.getByRole("option", { name: /Portuguese/i }));

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ targetLang: "pt" })
      );
    });
    expect(previewTextarea.value).toBe("");

    // Also verify qt://settings-changed clears stale manual preview
    fireEvent.change(previewTextarea, { target: { value: "Another manual edit" } });
    act(() => {
      settingsChangedHandler?.({
        ...DEFAULT_SETTINGS,
        livePreviewEnabled: false,
        targetLang: "tet",
        tone: "Formal",
      });
    });
    expect(previewTextarea.value).toBe("");

    // Pressing Enter now translates fresh for tet / Formal
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });
    await waitFor(() => {
      expect(ipc.translatePreview).toHaveBeenCalledWith({
        text: "Chào",
        sourceLang: "vi",
        targetLang: "tet",
        tone: "Formal",
      });
    });
  });

  it("BUG-08: counts Unicode scalar characters rather than UTF-16 code units for emojis", async () => {
    vi.mocked(ipc.getSettings).mockResolvedValue({
      ...DEFAULT_SETTINGS,
      maxInputChars: 5,
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    // 5 emojis = 10 UTF-16 code units, but 5 Unicode scalar characters
    const fiveEmojis = "😀😃😄😁😆";
    expect(fiveEmojis.length).toBe(10);

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: fiveEmojis } });

    expect(screen.getByText("5 / 5")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    // 6th emoji exceeds limit (6 / 5)
    fireEvent.change(sourceTextarea, { target: { value: `${fiveEmojis}😅` } });
    expect(screen.getByText("6 / 5")).toBeInTheDocument();
    expect(screen.getByRole("alert")).toHaveTextContent("6 / 5");
  });

  it("v0.2.0: toggles ON / OFF mode via header pill and switches Mode OFF Copy behavior", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, {
      clipboard: { writeText },
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    // Default ON mode
    const toggleBtn = screen.getByLabelText("Toggle auto input mode");
    expect(toggleBtn).toHaveTextContent("ON • Auto-Insert");
    expect(toggleBtn).toHaveAttribute("aria-pressed", "true");
    expect(
      screen.getByRole("button", { name: "Insert (Enter)" })
    ).toBeInTheDocument();
    expect(screen.getByText("Google Translate (Free)")).toBeInTheDocument();

    // Toggle to OFF mode
    fireEvent.click(toggleBtn);
    await waitFor(() => {
      expect(ipc.setAutoIntercept).toHaveBeenCalledWith(false);
    });

    expect(toggleBtn).toHaveTextContent("OFF • Manual Copy");
    expect(toggleBtn).toHaveAttribute("aria-pressed", "false");
    expect(
      screen.getByRole("button", { name: "Copy (Enter)" })
    ).toBeInTheDocument();

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;
    const previewTextarea = screen.getByLabelText(
      "Translated preview"
    ) as HTMLTextAreaElement;

    fireEvent.change(sourceTextarea, { target: { value: "Chào bạn" } });
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });

    await waitFor(() => {
      expect(ipc.commitTranslation).toHaveBeenCalled();
      expect(writeText).toHaveBeenCalledWith("Hello team");
    });

    // Mode OFF keeps text intact and shows copied confirmation
    expect(sourceTextarea.value).toBe("Chào bạn");
    expect(previewTextarea.value).toBe("Hello team");
    expect(
      screen.getByText("✓ Copied translation to clipboard!")
    ).toBeInTheDocument();

    // Esc in Mode OFF clears draft without calling cancelSession
    fireEvent.keyDown(sourceTextarea, { key: "Escape" });
    expect(sourceTextarea.value).toBe("");
    expect(previewTextarea.value).toBe("");
    expect(ipc.cancelSession).not.toHaveBeenCalled();

    // Close button (×) calls cancelSession
    fireEvent.click(screen.getByLabelText("Close bar"));
    expect(ipc.cancelSession).toHaveBeenCalledTimes(1);
  });

  it("v0.2.0: pre-populates initialText on qt://session-opened and appends qt://append-captured-text", async () => {
    vi.useFakeTimers();
    render(<FloatingBar />);
    await act(async () => {
      await Promise.resolve();
    });

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;

    act(() => {
      sessionOpenedHandler?.({
        settings: { ...DEFAULT_SETTINGS, livePreviewDebounceMs: 350 },
        initialText: "x",
      });
    });

    expect(sourceTextarea.value).toBe("x");

    act(() => {
      appendCapturedTextHandler?.("in chào");
    });

    expect(sourceTextarea.value).toBe("xin chào");
    expect(ipc.translatePreview).not.toHaveBeenCalled();

    await act(async () => {
      vi.advanceTimersByTime(350);
      await Promise.resolve();
    });

    expect(ipc.translatePreview).toHaveBeenCalledTimes(1);
    expect(ipc.translatePreview).toHaveBeenCalledWith({
      text: "xin chào",
      sourceLang: "vi",
      targetLang: "en",
      tone: "Neutral",
    });
  });

  it("Feature #1: searches and selects any of 105+ languages, updates recentLanguages, expands bar, and closes picker on Escape without cancelling session", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Xin chào" } });

    // Open target language picker -> expands window
    fireEvent.click(screen.getByLabelText("Target language"));
    expect(ipc.setFloatingBarExpanded).toHaveBeenCalledWith(true);

    // Pressing Escape inside picker closes ONLY picker without calling cancelSession
    const searchInput = screen.getByLabelText("Search languages");
    fireEvent.keyDown(searchInput, { key: "Escape" });
    expect(screen.queryByLabelText("Search languages")).not.toBeInTheDocument();
    expect(ipc.setFloatingBarExpanded).toHaveBeenLastCalledWith(false);
    expect(ipc.cancelSession).not.toHaveBeenCalled();

    // Re-open, search for Japanese via Vietnamese keyword, and select it
    fireEvent.click(screen.getByLabelText("Target language"));
    const searchInput2 = screen.getByLabelText("Search languages");
    fireEvent.change(searchInput2, { target: { value: "nhat ban" } });
    fireEvent.click(screen.getByRole("option", { name: /Japanese/i }));

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          targetLang: "ja",
          recentLanguages: expect.arrayContaining(["ja"]),
        })
      );
    });
    expect(
      (
        vi.mocked(ipc.saveSettings).mock.calls.at(-1)?.[0]
          .recentLanguages ?? []
      )[0]
    ).toBe("ja");
    expect(ipc.setFloatingBarExpanded).toHaveBeenLastCalledWith(false);
    expect(screen.getByLabelText("Target language")).toHaveTextContent(
      "Japanese"
    );
    expect(ipc.translatePreview).toHaveBeenCalledWith(
      expect.objectContaining({
        text: "Xin chào",
        targetLang: "ja",
      })
    );
  });

  it("displays formatted toggleModeHotkey on the ON/OFF header pill (macOS ⌘; and Windows Ctrl+;)", async () => {
    expect(ipc.formatShortcutDisplay("CommandOrControl+;", true)).toBe("⌘;");
    expect(ipc.formatShortcutDisplay("CommandOrControl+;", false)).toBe("Ctrl+;");
    expect(ipc.formatShortcutDisplay("CommandOrControl+Alt+T", true)).toBe(
      "⌘⌥T"
    );

    const platformSpy = vi
      .spyOn(navigator, "platform", "get")
      .mockReturnValue("MacIntel");

    try {
      render(<FloatingBar />);
      await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

      const toggleBtn = screen.getByLabelText("Toggle auto input mode");
      expect(toggleBtn).toHaveTextContent("ON • Auto-Insert (⌘;)");

      act(() => {
        settingsChangedHandler?.({
          ...DEFAULT_SETTINGS,
          autoInterceptEnabled: false,
          toggleModeHotkey: "CommandOrControl+E",
        });
      });

      expect(toggleBtn).toHaveTextContent("OFF • Manual Copy (⌘E)");
    } finally {
      platformSpy.mockRestore();
    }
  });

  it("Feature #2: automatically falls back to offline neural engine on NETWORK_UNAVAILABLE and inserts cleanly", async () => {
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([
      { id: "vi", downloaded: true, sizeBytes: 198 * 1024 * 1024 },
    ]);
    vi.mocked(ipc.translatePreview).mockRejectedValue({
      code: "NETWORK_UNAVAILABLE",
      message: "No internet connection.",
    });

    vi.useFakeTimers();
    render(<FloatingBar />);
    await act(async () => {
      await Promise.resolve();
    });

    const sourceTextarea = screen.getByLabelText(
      "Source text"
    ) as HTMLTextAreaElement;
    fireEvent.change(sourceTextarea, { target: { value: "Xin chào" } });

    await act(async () => {
      vi.advanceTimersByTime(350);
      await Promise.resolve();
    });

    expect(offlineEngine.translateOffline).toHaveBeenCalledWith(
      {
        text: "Xin chào",
        sourceLang: "vi",
        targetLang: "en",
        tone: "Neutral",
      },
      new Set(["vi"]),
      true
    );

    const preview = screen.getByLabelText(
      "Translated preview"
    ) as HTMLTextAreaElement;
    expect(preview.value).toBe("Offline hello");
    expect(screen.getByText("⚡ Offline Fallback")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();

    // Pressing Enter inserts the offline-translated preview cleanly
    await act(async () => {
      fireEvent.keyDown(sourceTextarea, { key: "Enter" });
      await Promise.resolve();
    });

    expect(ipc.commitTranslation).toHaveBeenCalledWith({
      sourceText: "Xin chào",
      translatedText: "Offline hello",
      sourceLang: "vi",
      targetLang: "en",
      tone: "Neutral",
    });
  });

  it("Feature #2: shows Download Offline Pack button when network fails and offline pack is missing", async () => {
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([]);
    vi.mocked(ipc.translatePreview).mockRejectedValue({
      code: "NETWORK_UNAVAILABLE",
      message: "Cannot reach translation service.",
    });

    render(<FloatingBar />);
    await waitFor(() => expect(ipc.listOfflinePacks).toHaveBeenCalled());

    const sourceTextarea = screen.getByLabelText("Source text");
    fireEvent.change(sourceTextarea, { target: { value: "Xin chào" } });
    fireEvent.keyDown(sourceTextarea, { key: "Enter" });

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(
        "Cannot reach translation service."
      );
    });

    const downloadBtn = screen.getByRole("button", {
      name: "Download Offline Pack",
    });
    fireEvent.click(downloadBtn);
    expect(ipc.openSettingsWindow).toHaveBeenCalledWith("offline");
  });

  it("v0.6.0: switches FloatingBar labels live when uiLanguage changes via qt://settings-changed", async () => {
    render(<FloatingBar />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    expect(document.documentElement.lang).toBe("en");
    expect(
      screen.getByRole("button", { name: "Insert (Enter)" })
    ).toBeInTheDocument();

    act(() => {
      settingsChangedHandler?.({ ...DEFAULT_SETTINGS, uiLanguage: "vi" });
    });
    expect(document.documentElement.lang).toBe("vi");
    expect(
      screen.getByRole("button", { name: "Chèn (Enter)" })
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Hủy" })).toBeInTheDocument();

    act(() => {
      settingsChangedHandler?.({ ...DEFAULT_SETTINGS, uiLanguage: "ja" });
    });
    expect(document.documentElement.lang).toBe("ja");
    expect(
      screen.getByRole("button", { name: "挿入 (Enter)" })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "キャンセル" })
    ).toBeInTheDocument();
  });
});
