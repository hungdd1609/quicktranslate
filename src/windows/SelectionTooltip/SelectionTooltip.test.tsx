import { describe, expect, it, vi, beforeEach } from "vitest";
import {
  render,
  screen,
  fireEvent,
  waitFor,
  act,
} from "@testing-library/react";
import { SelectionTooltip } from "./SelectionTooltip";
import * as ipc from "../../lib/ipc";
import * as offlineEngine from "../../lib/offlineEngine";
import {
  DEFAULT_SETTINGS,
  type SelectionEventPayload,
  type SelectionLookupResult,
} from "../../lib/types";

vi.mock("../../lib/ipc", async () => {
  const actual = await vi.importActual<typeof import("../../lib/ipc")>(
    "../../lib/ipc"
  );
  return {
    ...actual,
    getSettings: vi.fn(),
    saveSettings: vi.fn(),
    listOfflinePacks: vi.fn(),
    lookupSelection: vi.fn(),
    getLastSelectionEvent: vi.fn(),
    dismissSelectionTooltip: vi.fn(),
    setSelectionTooltipSize: vi.fn(),
    openSettingsWindow: vi.fn(),
    onSettingsChanged: vi.fn(),
    onSelectionTriggered: vi.fn(),
    onOfflinePacksChanged: vi.fn(),
    onOfflineDownloadProgress: vi.fn(),
  };
});

vi.mock("../../lib/offlineEngine", () => ({
  translateOffline: vi.fn(),
  clearOfflinePipelineCache: vi.fn(),
}));

describe("SelectionTooltip", () => {
  let selectionTriggeredHandler: ((p: SelectionEventPayload) => void) | null =
    null;
  let settingsChangedHandler:
    | ((s: import("../../lib/types").AppSettings) => void)
    | null = null;

  const dictResult: SelectionLookupResult = {
    mode: "dictionary",
    sourceText: "elaborate",
    detectedSourceLang: "en",
    targetLang: "vi",
    primaryTranslation: "chi tiết, tỉ mỉ",
    phonetic: "/ɪˈlæbəɹeɪt/",
    audioUrl: "https://example.com/elaborate.mp3",
    entries: [
      {
        partOfSpeech: "verb",
        meanings: ["trình bày chi tiết", "giải thích rõ thêm"],
        usageNote: "Thường đi với giới từ 'on' (elaborate on something).",
      },
      {
        partOfSpeech: "adjective",
        meanings: ["tỉ mỉ", "công phu"],
        usageNote: null,
      },
    ],
    examples: [
      {
        source: "Could you elaborate on that plan?",
        translation: "Bạn có thể giải thích chi tiết hơn về kế hoạch đó không?",
      },
    ],
    provider: "GoogleFree",
    latencyMs: 75,
  };

  beforeEach(() => {
    vi.clearAllMocks();
    selectionTriggeredHandler = null;
    settingsChangedHandler = null;

    vi.mocked(ipc.getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS });
    vi.mocked(ipc.saveSettings).mockImplementation(async (s) => s);
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([]);
    vi.mocked(ipc.getLastSelectionEvent).mockResolvedValue(null);
    vi.mocked(ipc.dismissSelectionTooltip).mockResolvedValue();
    vi.mocked(ipc.setSelectionTooltipSize).mockResolvedValue();
    vi.mocked(ipc.openSettingsWindow).mockResolvedValue();
    vi.mocked(ipc.onSettingsChanged).mockImplementation(async (cb) => {
      settingsChangedHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onOfflinePacksChanged).mockResolvedValue(() => {});
    vi.mocked(ipc.onOfflineDownloadProgress).mockResolvedValue(() => {});
    vi.mocked(ipc.onSelectionTriggered).mockImplementation(async (cb) => {
      selectionTriggeredHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.lookupSelection).mockResolvedValue(dictResult);
  });

  it("renders dictionary mode with headword, IPA, audio button, POS meanings, usageNote, and examples", async () => {
    const playMock = vi.fn().mockResolvedValue(undefined);
    const AudioMock = vi.fn().mockImplementation(function () {
      return { play: playMock };
    });
    vi.stubGlobal("Audio", AudioMock);

    try {
      vi.mocked(ipc.getLastSelectionEvent).mockResolvedValue({
        text: "elaborate",
        targetLang: "vi",
        requestId: 101,
      });

      render(<SelectionTooltip />);

      await waitFor(() => {
        expect(ipc.lookupSelection).toHaveBeenCalledWith({
          text: "elaborate",
          targetLang: "vi",
        });
      });

      expect(screen.getByText("📖 Dictionary")).toBeInTheDocument();
      expect(screen.getByText("EN → VI")).toBeInTheDocument();
      expect(screen.getByText("elaborate")).toBeInTheDocument();
      expect(screen.getByText("/ɪˈlæbəɹeɪt/")).toBeInTheDocument();
      expect(screen.getByText("chi tiết, tỉ mỉ")).toBeInTheDocument();
      expect(screen.getByText("verb")).toBeInTheDocument();
      expect(screen.getByText("adjective")).toBeInTheDocument();
      expect(
        screen.getByText(
          /Thường đi với giới từ 'on' \(elaborate on something\)\./
        )
      ).toBeInTheDocument();
      expect(
        screen.getByText(/Could you elaborate on that plan\?/)
      ).toBeInTheDocument();
      expect(
        screen.getByText(
          /Bạn có thể giải thích chi tiết hơn về kế hoạch đó không\?/
        )
      ).toBeInTheDocument();
      expect(ipc.setSelectionTooltipSize).toHaveBeenCalledWith(420, 350);

      // Deduplicates same requestId arriving via event
      act(() => {
        selectionTriggeredHandler?.({
          text: "elaborate",
          targetLang: "vi",
          requestId: 101,
        });
      });
      expect(ipc.lookupSelection).toHaveBeenCalledTimes(1);

      // Pronunciation audio click
      fireEvent.click(screen.getByLabelText("Pronounce word"));
      expect(AudioMock).toHaveBeenCalledWith(
        "https://example.com/elaborate.mp3"
      );
      expect(playMock).toHaveBeenCalledTimes(1);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("renders sentence mode, copies primary translation, and dismisses on Close or Escape", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, {
      clipboard: { writeText },
    });

    vi.mocked(ipc.lookupSelection).mockResolvedValue({
      mode: "sentence",
      sourceText: "Let us circle back tomorrow morning.",
      detectedSourceLang: "en",
      targetLang: "vi",
      primaryTranslation: "Hãy quay lại trao đổi vào sáng mai nhé.",
      phonetic: null,
      audioUrl: null,
      entries: [],
      examples: [],
      provider: "GoogleFree",
      latencyMs: 88,
    });

    render(<SelectionTooltip />);
    await waitFor(() => expect(ipc.onSelectionTriggered).toHaveBeenCalled());

    act(() => {
      selectionTriggeredHandler?.({
        text: "Let us circle back tomorrow morning.",
        targetLang: "vi",
        requestId: 202,
      });
    });

    await waitFor(() => {
      expect(
        screen.getByText("Hãy quay lại trao đổi vào sáng mai nhé.")
      ).toBeInTheDocument();
    });
    expect(screen.getByText("💬 Sentence")).toBeInTheDocument();

    // Copy translation
    fireEvent.click(screen.getByLabelText("Copy translation"));
    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith(
        "Hãy quay lại trao đổi vào sáng mai nhé."
      );
    });
    expect(screen.getByLabelText("Copy translation")).toHaveTextContent(
      "✓ Copied"
    );

    // Dismiss via Escape and Close button
    fireEvent.keyDown(window, { key: "Escape" });
    expect(ipc.dismissSelectionTooltip).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByLabelText("Close tooltip"));
    expect(ipc.dismissSelectionTooltip).toHaveBeenCalledTimes(2);
  });

  it("switches target language inside tooltip and re-fetches lookupSelection", async () => {
    render(<SelectionTooltip />);
    await waitFor(() => expect(ipc.onSelectionTriggered).toHaveBeenCalled());

    act(() => {
      selectionTriggeredHandler?.({
        text: "hello",
        targetLang: "vi",
        requestId: 301,
      });
    });

    await waitFor(() => {
      expect(ipc.lookupSelection).toHaveBeenCalledWith({
        text: "hello",
        targetLang: "vi",
      });
    });

    fireEvent.change(screen.getByLabelText("Tooltip target language"), {
      target: { value: "ja" },
    });

    await waitFor(() => {
      expect(ipc.lookupSelection).toHaveBeenCalledWith({
        text: "hello",
        targetLang: "ja",
      });
    });
  });

  it("falls back to offlineEngine automatically when lookupSelection fails with NETWORK_ERROR", async () => {
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([
      { id: "vi", downloaded: true, sizeBytes: 198 * 1024 * 1024 },
    ]);
    vi.mocked(ipc.lookupSelection).mockRejectedValue({
      code: "NETWORK_ERROR",
      message: "Offline",
    });
    vi.mocked(offlineEngine.translateOffline).mockResolvedValue({
      translatedText: "Xin chào thế giới",
      provider: "Offline",
      model: "opus-mt-en-vi",
      latencyMs: 28,
      usedOfflineFallback: true,
    });

    render(<SelectionTooltip />);
    await waitFor(() => expect(ipc.listOfflinePacks).toHaveBeenCalled());

    act(() => {
      selectionTriggeredHandler?.({
        text: "Hello world",
        targetLang: "vi",
        requestId: 401,
      });
    });

    await waitFor(() => {
      expect(screen.getByText("Xin chào thế giới")).toBeInTheDocument();
    });
    expect(screen.getByText("⚡ Offline Fallback")).toBeInTheDocument();
  });

  it("v0.6.0: updates tooltip UI strings live when uiLanguage changes via qt://settings-changed", async () => {
    vi.mocked(ipc.getLastSelectionEvent).mockResolvedValue({
      text: "elaborate",
      targetLang: "vi",
      requestId: 501,
    });

    render(<SelectionTooltip />);
    await waitFor(() => expect(ipc.onSettingsChanged).toHaveBeenCalled());
    await waitFor(() =>
      expect(screen.getByText("📖 Dictionary")).toBeInTheDocument()
    );
    expect(screen.getByText("Meanings & Usage")).toBeInTheDocument();
    expect(document.documentElement.lang).toBe("en");

    act(() => {
      settingsChangedHandler?.({ ...DEFAULT_SETTINGS, uiLanguage: "vi" });
    });
    expect(document.documentElement.lang).toBe("vi");
    expect(screen.getByText("📖 Từ điển")).toBeInTheDocument();
    expect(screen.getByText("Nghĩa & Cách dùng")).toBeInTheDocument();

    act(() => {
      settingsChangedHandler?.({ ...DEFAULT_SETTINGS, uiLanguage: "ja" });
    });
    expect(document.documentElement.lang).toBe("ja");
    expect(screen.getByText("📖 辞書")).toBeInTheDocument();
    expect(screen.getByText("意味と用法")).toBeInTheDocument();
  });
});
