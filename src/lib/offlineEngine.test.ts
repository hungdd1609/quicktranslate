import { describe, expect, it, vi, beforeEach } from "vitest";
import { clearOfflinePipelineCache, translateOffline } from "./offlineEngine";

const mockEnv = {
  allowRemoteModels: true,
  allowLocalModels: false,
  localModelPath: "",
  backends: {
    onnx: {
      wasm: {
        wasmPaths: "",
        numThreads: 4,
      },
    },
  },
};

const mockPipelineImpl = vi.fn();

vi.mock("@xenova/transformers", () => ({
  env: mockEnv,
  pipeline: mockPipelineImpl,
}));

describe("offlineEngine", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    clearOfflinePipelineCache();
    mockEnv.allowRemoteModels = true;
    mockEnv.allowLocalModels = false;
    mockEnv.localModelPath = "";
    mockEnv.backends.onnx.wasm.wasmPaths = "";
    mockEnv.backends.onnx.wasm.numThreads = 4;
  });

  it("configures transformers env strictly for local models and translates 1-hop vi -> en", async () => {
    const viEnFn = vi.fn(async (text: string) => [
      { translation_text: `EN(${text})` },
    ]);
    mockPipelineImpl.mockResolvedValueOnce(viEnFn);

    const res = await translateOffline(
      {
        text: "Xin chào",
        sourceLang: "vi",
        targetLang: "en",
        tone: "Neutral",
      },
      new Set(["vi"]),
      false
    );

    expect(mockEnv.allowRemoteModels).toBe(false);
    expect(mockEnv.allowLocalModels).toBe(true);
    expect(mockEnv.localModelPath).toMatch(
      /^(qtmodel:\/\/localhost\/|http:\/\/qtmodel\.localhost\/)$/
    );
    expect(mockEnv.backends.onnx.wasm.wasmPaths).toBe("/ort-wasm/");
    expect(mockEnv.backends.onnx.wasm.numThreads).toBe(1);

    expect(mockPipelineImpl).toHaveBeenCalledWith(
      "translation",
      "Xenova/opus-mt-vi-en",
      { quantized: true }
    );
    expect(res).toMatchObject({
      translatedText: "EN(Xin chào)",
      provider: "Offline",
      model: "opus-mt-vi-en",
      usedOfflineFallback: false,
    });
  });

  it("translates 2-hop pivot vi -> pt with >>pt<< prefix and preserves multi-line newlines", async () => {
    const viEnFn = vi.fn(async (text: string) => [
      { translation_text: `en:${text}` },
    ]);
    const enPtFn = vi.fn(async (text: string) => [
      { translation_text: `pt(${text})` },
    ]);

    mockPipelineImpl.mockImplementation(async (_task: string, repo: string) => {
      if (repo === "Xenova/opus-mt-vi-en") {
        return viEnFn;
      }
      if (repo === "Xenova/opus-mt-en-ROMANCE") {
        return enPtFn;
      }
      throw new Error(`Unexpected repo: ${repo}`);
    });

    const res = await translateOffline(
      {
        text: "Xin chào\n\nCảm ơn",
        sourceLang: "vi",
        targetLang: "pt",
        tone: "Formal",
      },
      new Set(["vi", "pt"]),
      true
    );

    expect(enPtFn).toHaveBeenCalledWith(">>pt<< en:Xin chào");
    expect(enPtFn).toHaveBeenCalledWith(">>pt<< en:Cảm ơn");
    expect(res.translatedText).toBe(
      "pt(>>pt<< en:Xin chào)\n\npt(>>pt<< en:Cảm ơn)"
    );
    expect(res.model).toBe("opus-mt-vi-en → opus-mt-en-ROMANCE");
    expect(res.usedOfflineFallback).toBe(true);
  });

  it("throws OFFLINE_PACK_MISSING when required language pack is not downloaded", async () => {
    await expect(
      translateOffline(
        {
          text: "Xin chào",
          sourceLang: "vi",
          targetLang: "ja",
          tone: "Neutral",
        },
        new Set(["vi"]), // missing "ja"
        false
      )
    ).rejects.toMatchObject({
      code: "OFFLINE_PACK_MISSING",
    });
  });

  it("caches up to 3 pipelines (LRU) and resets on clearOfflinePipelineCache", async () => {
    mockPipelineImpl.mockImplementation(async (_task: string, repo: string) => {
      return async (text: string) => [{ translation_text: `${repo}:${text}` }];
    });

    const packs = new Set(["vi", "ja", "fr", "de"]);

    // Load 4 distinct repos -> 1st ("opus-mt-vi-en") gets evicted
    await translateOffline(
      { text: "a", sourceLang: "vi", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    await translateOffline(
      { text: "b", sourceLang: "ja", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    await translateOffline(
      { text: "c", sourceLang: "fr", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    await translateOffline(
      { text: "d", sourceLang: "de", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    expect(mockPipelineImpl).toHaveBeenCalledTimes(4);

    // Calling "de" again hits cache (still 4 calls)
    await translateOffline(
      { text: "d2", sourceLang: "de", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    expect(mockPipelineImpl).toHaveBeenCalledTimes(4);

    // Calling "vi" again reloads because it was evicted (5 calls)
    await translateOffline(
      { text: "a2", sourceLang: "vi", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    expect(mockPipelineImpl).toHaveBeenCalledTimes(5);

    clearOfflinePipelineCache();
    await translateOffline(
      { text: "a3", sourceLang: "vi", targetLang: "en", tone: "Neutral" },
      packs,
      false
    );
    expect(mockPipelineImpl).toHaveBeenCalledTimes(6);
  });
});
