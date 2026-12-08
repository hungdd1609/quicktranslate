import { describe, expect, it, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor, act, within } from "@testing-library/react";
import { SettingsWindow } from "./SettingsWindow";
import * as ipc from "../../lib/ipc";
import type { OfflineDownloadProgress } from "../../lib/offlineCatalog";
import { DEFAULT_SETTINGS, type HistoryItem } from "../../lib/types";

vi.mock("../../lib/ipc", async () => {
  const actual = await vi.importActual<typeof import("../../lib/ipc")>(
    "../../lib/ipc"
  );
  return {
    ...actual,
    getSettings: vi.fn(),
    saveSettings: vi.fn(),
    getKeyStatus: vi.fn(),
    setApiKey: vi.fn(),
    deleteApiKey: vi.fn(),
    setSelectionTranslate: vi.fn(),
    testProviderConnection: vi.fn(),
    getHistory: vi.fn(),
    clearHistory: vi.fn(),
    checkOsPermissions: vi.fn(),
    openAccessibilitySettings: vi.fn(),
    listOfflinePacks: vi.fn(),
    downloadOfflinePack: vi.fn(),
    cancelOfflineDownload: vi.fn(),
    deleteOfflinePack: vi.fn(),
    onSettingsChanged: vi.fn(),
    onOpenSettingsTab: vi.fn(),
    onOfflineDownloadProgress: vi.fn(),
    onOfflinePacksChanged: vi.fn(),
  };
});

describe("SettingsWindow", () => {
  let openTabHandler: ((tab: string) => void) | null = null;
  let offlineProgressHandler: ((p: OfflineDownloadProgress) => void) | null =
    null;

  beforeEach(() => {
    vi.clearAllMocks();
    openTabHandler = null;
    offlineProgressHandler = null;
    vi.mocked(ipc.getSettings).mockResolvedValue({ ...DEFAULT_SETTINGS });
    vi.mocked(ipc.saveSettings).mockImplementation(async (s) => s);
    vi.mocked(ipc.setSelectionTranslate).mockImplementation(async (enabled) => ({
      ...DEFAULT_SETTINGS,
      selectionTranslateEnabled: enabled,
    }));
    vi.mocked(ipc.getKeyStatus).mockImplementation(async (provider) => {
      if (provider === "GoogleFree") {
        return {
          provider: "GoogleFree",
          hasKey: true,
          source: "builtin",
        };
      }
      return {
        provider,
        hasKey: false,
        source: "none",
      };
    });
    vi.mocked(ipc.setApiKey).mockResolvedValue({
      provider: "Gemini",
      hasKey: true,
      source: "keychain",
    });
    vi.mocked(ipc.deleteApiKey).mockResolvedValue({
      provider: "Gemini",
      hasKey: false,
      source: "none",
    });
    vi.mocked(ipc.testProviderConnection).mockResolvedValue({
      translatedText: "Hello",
      provider: "GoogleFree",
      model: "google-translate-free",
      latencyMs: 142,
    });
    vi.mocked(ipc.getHistory).mockResolvedValue([]);
    vi.mocked(ipc.clearHistory).mockResolvedValue();
    vi.mocked(ipc.checkOsPermissions).mockResolvedValue({
      platform: "macos",
      accessibilityGranted: false,
      canOpenAccessibilitySettings: true,
    });
    vi.mocked(ipc.openAccessibilitySettings).mockResolvedValue();
    vi.mocked(ipc.onSettingsChanged).mockResolvedValue(() => {});
    vi.mocked(ipc.onOpenSettingsTab).mockImplementation(async (cb) => {
      openTabHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([
      { id: "vi", downloaded: false, sizeBytes: 0 },
      { id: "ja", downloaded: false, sizeBytes: 0 },
    ]);
    vi.mocked(ipc.downloadOfflinePack).mockResolvedValue({
      id: "ja",
      downloaded: true,
      sizeBytes: 195 * 1024 * 1024,
    });
    vi.mocked(ipc.cancelOfflineDownload).mockResolvedValue();
    vi.mocked(ipc.deleteOfflinePack).mockResolvedValue();
    vi.mocked(ipc.onOfflineDownloadProgress).mockImplementation(async (cb) => {
      offlineProgressHandler = cb;
      return () => {};
    });
    vi.mocked(ipc.onOfflinePacksChanged).mockResolvedValue(() => {});
  });

  it("defaults to GoogleFree with Built-in Free badge and manages Gemini/OpenAI keys + Test Connection", async () => {
    render(<SettingsWindow />);

    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    // GoogleFree is default: Built-in Free badge, no API key input shown, Test Connection works
    expect(screen.getByText("Built-in Free")).toBeInTheDocument();
    expect(screen.queryByLabelText("API key")).not.toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Test Connection" }));
    await waitFor(() => {
      expect(ipc.testProviderConnection).toHaveBeenCalledWith("GoogleFree");
    });

    // Switch to Gemini: shows API key input and OS Keychain management
    fireEvent.click(screen.getByRole("radio", { name: /Google Gemini AI/i }));
    await waitFor(() => {
      expect(ipc.getKeyStatus).toHaveBeenCalledWith("Gemini");
    });
    expect(screen.getByText("Missing Key")).toBeInTheDocument();

    // Save API key
    fireEvent.change(screen.getByLabelText("API key"), {
      target: { value: "AIza-secret-test" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save Key" }));

    await waitFor(() => {
      expect(ipc.setApiKey).toHaveBeenCalledWith("Gemini", "AIza-secret-test");
    });
    expect(screen.getByText("Saved in Keychain")).toBeInTheDocument();

    // Test Connection on Gemini
    vi.mocked(ipc.testProviderConnection).mockResolvedValueOnce({
      translatedText: "Hello",
      provider: "Gemini",
      model: "gemini-2.5-flash",
      latencyMs: 142,
    });
    fireEvent.click(screen.getByRole("button", { name: "Test Connection" }));
    await waitFor(() => {
      expect(ipc.testProviderConnection).toHaveBeenCalledWith("Gemini");
    });
    expect(
      screen.getByText("Connected (Gemini · gemini-2.5-flash) in 142 ms")
    ).toBeInTheDocument();

    // Remove key
    fireEvent.click(screen.getByRole("button", { name: "Remove Key" }));
    await waitFor(() => {
      expect(ipc.deleteApiKey).toHaveBeenCalledWith("Gemini");
    });
    expect(screen.getByText("Missing Key")).toBeInTheDocument();

    // Switch to OpenAI-Compatible and verify localhost/LAN/Tailscale hint & preset
    fireEvent.click(screen.getByRole("radio", { name: /OpenAI-Compatible/i }));
    await waitFor(() => {
      expect(ipc.getKeyStatus).toHaveBeenCalledWith("OpenAiCompat");
    });
    const baseUrlInput = screen.getByLabelText(
      "OpenAI-compatible base URL"
    ) as HTMLInputElement;
    expect(baseUrlInput).toBeInTheDocument();
    expect(
      screen.getByText(/HTTPS is required for public internet hosts/i)
    ).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: "Ollama (Local / Tailscale)" })
    );
    expect(baseUrlInput.value).toBe("http://127.0.0.1:11434/api/chat");
    expect(screen.getByText("Built-in Local")).toBeInTheDocument();

    fireEvent.change(baseUrlInput, {
      target: { value: "http://100.76.152.91:11434/api/chat" },
    });
    expect(screen.getByText("Built-in Local")).toBeInTheDocument();
  });

  it("toggles ON / OFF Input Mode in Shortcuts & Behavior tab", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Shortcuts & Behavior" }));
    const modeCheckbox = screen.getByLabelText(
      "ON / OFF Input Mode"
    ) as HTMLInputElement;
    expect(modeCheckbox.checked).toBe(true);

    fireEvent.click(modeCheckbox);
    expect(modeCheckbox.checked).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Save Preferences" }));
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ autoInterceptEnabled: false })
      );
    });
  });

  it("records global hotkey and reverts on OS shortcut conflict error", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Shortcuts & Behavior" }));

    const recorderBtn = screen.getByLabelText("Record hotkey");
    fireEvent.click(recorderBtn);
    expect(recorderBtn).toHaveTextContent("Press keys...");

    fireEvent.keyDown(recorderBtn, {
      key: " ",
      code: "Space",
      ctrlKey: true,
      shiftKey: true,
    });

    expect(
      (screen.getByLabelText("Global hotkey") as HTMLInputElement).value
    ).toBe("CommandOrControl+Shift+Space");

    // Simulate OS hotkey conflict on save
    vi.mocked(ipc.saveSettings).mockRejectedValueOnce({
      code: "HOTKEY_CONFLICT",
      message: "Shortcut is already registered by another app.",
    });

    fireEvent.click(screen.getByRole("button", { name: "Save Preferences" }));

    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(
        "Shortcut is already registered by another app."
      );
    });

    // Hotkey reverts to previous working hotkey
    expect(
      (screen.getByLabelText("Global hotkey") as HTMLInputElement).value
    ).toBe("CommandOrControl+Alt+T");
  });

  it("handles opt-in History toggle, copy, and clear history", async () => {
    const sampleHistory: HistoryItem[] = [
      {
        id: "h-1",
        timestampMs: 1733370000000,
        sourceLang: "Vi",
        targetLang: "En",
        tone: "Formal",
        sourceText: "Xin chào anh",
        translatedText: "Hello sir",
      },
    ];
    vi.mocked(ipc.getHistory).mockResolvedValue(sampleHistory);

    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.assign(navigator, {
      clipboard: { writeText },
    });

    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "History (Opt-in)" }));

    expect(
      screen.getByText(/Local translation history is currently OFF/i)
    ).toBeInTheDocument();

    // Enable opt-in history
    const toggle = screen.getByLabelText("Enable local translation history");
    fireEvent.click(toggle);

    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ historyEnabled: true })
      );
      expect(ipc.getHistory).toHaveBeenCalled();
    });

    expect(screen.getByText("Hello sir")).toBeInTheDocument();
    expect(
      screen.getByText("Vietnamese → English · Formal")
    ).toBeInTheDocument();

    // Copy history item translation and source
    fireEvent.click(screen.getByRole("button", { name: "Copy Translation" }));
    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith("Hello sir");
    });

    fireEvent.click(screen.getByRole("button", { name: "Copy Source" }));
    await waitFor(() => {
      expect(writeText).toHaveBeenCalledWith("Xin chào anh");
    });

    // Clear history
    fireEvent.click(screen.getByRole("button", { name: "Clear History" }));
    await waitFor(() => {
      expect(ipc.clearHistory).toHaveBeenCalledTimes(1);
    });
    expect(screen.queryByText("Hello sir")).not.toBeInTheDocument();
  });

  it("displays macOS Accessibility onboarding and re-check action, plus Windows UIPI notice", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.checkOsPermissions).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Permissions" }));

    expect(screen.getByText("Permission Required")).toBeInTheDocument();
    expect(
      screen.getByText("macOS Accessibility Permission")
    ).toBeInTheDocument();

    fireEvent.click(
      screen.getByRole("button", { name: "Open macOS Accessibility Settings" })
    );
    expect(ipc.openAccessibilitySettings).toHaveBeenCalledTimes(1);

    vi.mocked(ipc.checkOsPermissions).mockResolvedValueOnce({
      platform: "macos",
      accessibilityGranted: true,
      canOpenAccessibilitySettings: true,
    });

    fireEvent.click(screen.getByRole("button", { name: "Re-check Permission" }));
    await waitFor(() => {
      expect(screen.getByText("Permission Granted")).toBeInTheDocument();
    });

    // Verify Windows UIPI UI rendering
    vi.mocked(ipc.checkOsPermissions).mockResolvedValueOnce({
      platform: "windows",
      accessibilityGranted: true,
      canOpenAccessibilitySettings: false,
    });
    fireEvent.click(screen.getByRole("button", { name: "Re-check Permission" }));
    await waitFor(() => {
      expect(
        screen.getByText("Windows Administrator (UIPI) Behavior")
      ).toBeInTheDocument();
    });
  });

  it("BUG-01: switches directly to permissions tab on qt://open-settings-tab", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.onOpenSettingsTab).toHaveBeenCalled());

    expect(
      screen.getByRole("tab", { name: "Provider & API Keys" })
    ).toHaveAttribute("aria-selected", "true");

    await act(async () => {
      openTabHandler?.("permissions");
      await Promise.resolve();
    });

    await waitFor(() => {
      expect(
        screen.getByRole("tab", { name: "Permissions" })
      ).toHaveAttribute("aria-selected", "true");
    });
    expect(
      screen.getByText("macOS Accessibility Permission")
    ).toBeInTheDocument();
  });

  it("BUG-07: maps punctuation keys in Hotkey Recorder and stops recording on blur", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Shortcuts & Behavior" }));

    const recorderBtn = screen.getByLabelText("Record hotkey");
    fireEvent.click(recorderBtn);
    expect(recorderBtn).toHaveTextContent("Press keys...");

    fireEvent.keyDown(recorderBtn, {
      key: ".",
      code: "Period",
      ctrlKey: true,
      altKey: true,
    });

    expect(
      (screen.getByLabelText("Global hotkey") as HTMLInputElement).value
    ).toBe("CommandOrControl+Alt+.");

    // Blur stops active recording
    fireEvent.click(recorderBtn);
    expect(recorderBtn).toHaveTextContent("Press keys...");
    fireEvent.blur(recorderBtn);
    expect(recorderBtn).toHaveTextContent("Record Hotkey");
  });

  it("records, picks preset, saves, and rolls back toggleModeHotkey on ShortcutConflict", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Shortcuts & Behavior" }));

    const toggleInput = screen.getByLabelText(
      "Toggle ON/OFF shortcut"
    ) as HTMLInputElement;
    expect(toggleInput.value).toBe("CommandOrControl+;");

    // Quick-pick preset CommandOrControl+E
    fireEvent.click(
      screen.getByRole("button", {
        name: "Set toggle shortcut CommandOrControl+E",
      })
    );
    expect(toggleInput.value).toBe("CommandOrControl+E");

    // Record custom shortcut CommandOrControl+'
    const recordBtn = screen.getByLabelText("Record toggle shortcut");
    fireEvent.click(recordBtn);
    expect(recordBtn).toHaveTextContent("Stop");

    fireEvent.keyDown(recordBtn, {
      key: "'",
      code: "Quote",
      metaKey: true,
    });
    expect(toggleInput.value).toBe("CommandOrControl+'");
    expect(recordBtn).toHaveTextContent("Record Shortcut");

    // Successful save persists new toggleModeHotkey
    fireEvent.click(screen.getByRole("button", { name: "Save Shortcut" }));
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ toggleModeHotkey: "CommandOrControl+'" })
      );
    });

    // Conflict rollback when trying to save conflicting shortcut
    fireEvent.click(
      screen.getByRole("button", {
        name: "Set toggle shortcut CommandOrControl+;",
      })
    );
    vi.mocked(ipc.saveSettings).mockRejectedValueOnce({
      code: "ShortcutConflict",
      message: "Toggle shortcut conflicts with Floating Bar hotkey.",
    });

    fireEvent.click(screen.getByRole("button", { name: "Save Shortcut" }));
    await waitFor(() => {
      expect(screen.getByRole("alert")).toHaveTextContent(
        "Toggle shortcut conflicts with Floating Bar hotkey."
      );
    });

    // Rolled back to last saved toggleModeHotkey
    expect(toggleInput.value).toBe("CommandOrControl+'");
  });

  it("Feature #1: configures default source and target languages from 105+ languages via modal LanguagePicker", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Shortcuts & Behavior" }));

    const sourceBtn = screen.getByLabelText("Default source language");
    const targetBtn = screen.getByLabelText("Default target language");
    expect(sourceBtn).toHaveTextContent("Vietnamese");
    expect(targetBtn).toHaveTextContent("English");

    // Pick Korean as default target language via Vietnamese search keyword
    fireEvent.click(targetBtn);
    const searchInput = screen.getByLabelText("Search languages");
    fireEvent.change(searchInput, { target: { value: "han quoc" } });
    fireEvent.click(screen.getByRole("option", { name: /Korean/i }));

    expect(targetBtn).toHaveTextContent("Korean");

    // Picking Korean as source auto-swaps target back to Vietnamese
    fireEvent.click(sourceBtn);
    const searchInput2 = screen.getByLabelText("Search languages");
    fireEvent.change(searchInput2, { target: { value: "한국어" } });
    fireEvent.click(screen.getByRole("option", { name: /Korean/i }));

    expect(sourceBtn).toHaveTextContent("Korean");
    expect(targetBtn).toHaveTextContent("Vietnamese");

    fireEvent.click(screen.getByRole("button", { name: "Save Preferences" }));
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          sourceLang: "ko",
          targetLang: "vi",
          recentLanguages: expect.arrayContaining(["ko"]),
        })
      );
    });
  });

  it("Feature #2: manages Offline Languages packs, live progress, delete, and offlineFallbackEnabled toggle", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Offline Languages" }));

    expect(screen.getByText("English (Hub Language)")).toBeInTheDocument();
    expect(screen.getByText("Built-in Ready")).toBeInTheDocument();

    // Toggle offlineFallbackEnabled
    const fallbackToggle = screen.getByLabelText(
      "Automatic offline fallback"
    ) as HTMLInputElement;
    expect(fallbackToggle.checked).toBe(true);
    fireEvent.click(fallbackToggle);
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ offlineFallbackEnabled: false })
      );
    });

    // Filter packs to Japanese
    fireEvent.change(screen.getByLabelText("Filter offline packs"), {
      target: { value: "Japanese" },
    });
    const packList = document.querySelector(".offline-pack-list") as HTMLElement;
    expect(within(packList).getByText(/日本語/)).toBeInTheDocument();
    expect(within(packList).queryByText(/Tiếng Việt/)).not.toBeInTheDocument();

    // Click Download on Japanese pack
    fireEvent.click(screen.getByRole("button", { name: "Download" }));
    await waitFor(() => {
      expect(ipc.downloadOfflinePack).toHaveBeenCalledWith("ja");
    });

    // Simulate live download progress event
    act(() => {
      offlineProgressHandler?.({
        packId: "ja",
        downloadedBytes: 50 * 1024 * 1024,
        totalBytes: 100 * 1024 * 1024,
        currentFile: "onnx/encoder_model_quantized.onnx",
        percent: 50,
        status: "downloading",
      });
    });

    expect(screen.getByRole("progressbar")).toHaveAttribute(
      "aria-valuenow",
      "50"
    );
    expect(screen.getByRole("button", { name: "Cancel" })).toBeInTheDocument();

    // Complete download and verify Downloaded ✓ + Delete
    vi.mocked(ipc.listOfflinePacks).mockResolvedValue([
      { id: "vi", downloaded: false, sizeBytes: 0 },
      { id: "ja", downloaded: true, sizeBytes: 195 * 1024 * 1024 },
    ]);
    await act(async () => {
      offlineProgressHandler?.({
        packId: "ja",
        downloadedBytes: 100 * 1024 * 1024,
        totalBytes: 100 * 1024 * 1024,
        currentFile: "done",
        percent: 100,
        status: "completed",
      });
      await Promise.resolve();
    });

    await waitFor(() => {
      expect(screen.getByText("Downloaded ✓")).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    await waitFor(() => {
      expect(ipc.deleteOfflinePack).toHaveBeenCalledWith("ja");
    });
  });

  it("v0.5.0: configures Mouse Selection Translate toggle and selectionTargetLang in Shortcuts & Behavior", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    fireEvent.click(screen.getByRole("tab", { name: "Shortcuts & Behavior" }));

    const toggle = screen.getByLabelText(
      "Enable mouse selection translate"
    ) as HTMLInputElement;
    expect(toggle.checked).toBe(true);

    fireEvent.click(toggle);
    await waitFor(() => {
      expect(ipc.setSelectionTranslate).toHaveBeenCalledWith(false);
    });

    const scanShortcutInput = screen.getByLabelText(
      "Toggle selection scan shortcut"
    ) as HTMLInputElement;
    expect(scanShortcutInput.value).toBe("CommandOrControl+Shift+E");

    fireEvent.click(
      screen.getByLabelText(
        "Set selection scan shortcut CommandOrControl+Alt+S"
      )
    );
    expect(scanShortcutInput.value).toBe("CommandOrControl+Alt+S");

    const langBtn = screen.getByLabelText("Tooltip translation language");
    expect(langBtn).toHaveTextContent("Vietnamese");

    fireEvent.click(langBtn);
    fireEvent.change(screen.getByLabelText("Search languages"), {
      target: { value: "Japanese" },
    });
    fireEvent.click(screen.getByRole("option", { name: /Japanese/i }));
    expect(langBtn).toHaveTextContent("Japanese");

    fireEvent.click(screen.getByRole("button", { name: "Save Preferences" }));
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({
          targetLang: "en",
          selectionTargetLang: "ja",
          toggleSelectionHotkey: "CommandOrControl+Alt+S",
        })
      );
    });
  });

  it("v0.6.0: switches UI language live via sidebar switcher and persists immediately", async () => {
    render(<SettingsWindow />);
    await waitFor(() => expect(ipc.getSettings).toHaveBeenCalled());

    expect(document.documentElement.lang).toBe("en");
    expect(
      screen.getByRole("tab", { name: "Provider & API Keys" })
    ).toBeInTheDocument();

    const uiSelect = screen.getByLabelText("UI language") as HTMLSelectElement;
    expect(uiSelect.value).toBe("en");

    fireEvent.change(uiSelect, { target: { value: "vi" } });
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ uiLanguage: "vi" })
      );
    });
    expect(document.documentElement.lang).toBe("vi");
    expect(
      screen.getByRole("tab", { name: "Nguồn dịch & API Key" })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("heading", { name: "Nguồn dịch thuật" })
    ).toBeInTheDocument();

    fireEvent.change(uiSelect, { target: { value: "ja" } });
    await waitFor(() => {
      expect(ipc.saveSettings).toHaveBeenCalledWith(
        expect.objectContaining({ uiLanguage: "ja" })
      );
    });
    expect(document.documentElement.lang).toBe("ja");
    expect(
      screen.getByRole("tab", { name: "翻訳エンジン & APIキー" })
    ).toBeInTheDocument();
  });
});
