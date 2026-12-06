import { normalizeLanguageCode } from "./languages";
import { resolveOfflineRoute } from "./offlineCatalog";
import type {
  IpcErrorPayload,
  TranslatePreviewRequest,
  TranslateResult,
} from "./types";

type TranslationPipelineFn = (
  input: string
) => Promise<
  | Array<{ translation_text?: string }>
  | { translation_text?: string }
>;

const MAX_CACHED_PIPELINES = 3;
const pipelineCache = new Map<string, Promise<TranslationPipelineFn>>();
let envConfigured = false;

async function getTransformersModule() {
  const mod = await import("@xenova/transformers");
  if (!envConfigured) {
    const envObj = mod.env as unknown as {
      allowRemoteModels: boolean;
      allowLocalModels: boolean;
      useBrowserCache: boolean;
      localModelPath: string;
      backends?: {
        onnx?: {
          wasm?: {
            wasmPaths?: string;
            numThreads?: number;
          };
        };
      };
    };

    envObj.allowRemoteModels = false;
    envObj.allowLocalModels = true;
    envObj.useBrowserCache = false;

    const isWin =
      typeof navigator !== "undefined" &&
      /Win/i.test(navigator.platform || navigator.userAgent);
    envObj.localModelPath = isWin
      ? "http://qtmodel.localhost/"
      : "qtmodel://localhost/";

    if (envObj.backends?.onnx?.wasm) {
      envObj.backends.onnx.wasm.wasmPaths = "/ort-wasm/";
      envObj.backends.onnx.wasm.numThreads = 1;
    }

    envConfigured = true;
  }
  return mod;
}

async function getPipeline(repo: string): Promise<TranslationPipelineFn> {
  const cached = pipelineCache.get(repo);
  if (cached) {
    // Refresh LRU order
    pipelineCache.delete(repo);
    pipelineCache.set(repo, cached);
    return cached;
  }

  if (pipelineCache.size >= MAX_CACHED_PIPELINES) {
    const oldestRepo = pipelineCache.keys().next().value;
    if (oldestRepo !== undefined) {
      pipelineCache.delete(oldestRepo);
    }
  }

  const promise = (async () => {
    const { pipeline } = await getTransformersModule();
    const pipe = await pipeline("translation", repo, { quantized: true });
    return pipe as unknown as TranslationPipelineFn;
  })().catch((err) => {
    pipelineCache.delete(repo);
    throw err;
  });

  pipelineCache.set(repo, promise);
  return promise;
}

export function clearOfflinePipelineCache(): void {
  pipelineCache.clear();
  envConfigured = false;
}

function extractTranslatedText(
  output:
    | Array<{ translation_text?: string }>
    | { translation_text?: string }
): string {
  if (Array.isArray(output)) {
    return output[0]?.translation_text ?? "";
  }
  return output?.translation_text ?? "";
}

export async function translateOffline(
  req: TranslatePreviewRequest,
  downloadedPackIds: ReadonlySet<string>,
  usedFallback: boolean
): Promise<TranslateResult> {
  const sourceCode = normalizeLanguageCode(req.sourceLang, true);
  const targetCode = normalizeLanguageCode(req.targetLang, false);

  const route = resolveOfflineRoute(
    sourceCode,
    targetCode,
    req.text,
    downloadedPackIds
  );

  if (!route) {
    throw {
      code: "OFFLINE_PACK_MISSING",
      message:
        "Offline language pack not downloaded yet for this language pair.",
    } satisfies IpcErrorPayload;
  }

  const startedAt =
    typeof performance !== "undefined" ? performance.now() : Date.now();

  const lines = req.text.split("\n");
  const translatedLines: string[] = [];

  for (const line of lines) {
    if (!line.trim()) {
      translatedLines.push(line);
      continue;
    }

    let currentText = line;
    for (const step of route.steps) {
      const pipe = await getPipeline(step.repo);
      const stepInput = step.prefix ? `${step.prefix}${currentText}` : currentText;
      const result = await pipe(stepInput);
      currentText = extractTranslatedText(result).trim();
    }
    translatedLines.push(currentText);
  }

  const finishedAt =
    typeof performance !== "undefined" ? performance.now() : Date.now();

  return {
    translatedText: translatedLines.join("\n"),
    provider: "Offline",
    model: route.steps
      .map((step) => step.repo.replace("Xenova/", ""))
      .join(" → "),
    latencyMs: Math.max(1, Math.round(finishedAt - startedAt)),
    usedOfflineFallback: usedFallback,
  };
}
