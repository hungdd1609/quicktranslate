export interface ModelSpec {
  repo: string;
  /** Optional target language token prefix required by multilingual Opus-MT models (e.g. ">>vie<< ", ">>pt<< ") */
  prefix: string;
}

export interface OfflineLanguagePackSpec {
  /** Pack identifier (e.g. "vi", "zh", "ja", "ko", "pt", "fr", ...) */
  id: string;
  name: string;
  nativeName: string;
  /** Canonical QuickTranslate language codes covered by this pack */
  langCodes: string[];
  approxSizeMb: number;
  /** Highlighted among the Top 10 Popular Global Community Languages */
  popular?: boolean;
  /** Model translating from this language into English ("en") */
  toEn: ModelSpec;
  /** Model(s) translating from English ("en") into each covered language code */
  fromEn: Record<string, ModelSpec>;
}

export interface OfflinePackStatus {
  id: string;
  downloaded: boolean;
  sizeBytes: number;
}

export interface OfflineDownloadProgress {
  packId: string;
  downloadedBytes: number;
  totalBytes: number;
  currentFile: string;
  percent: number;
  status: "downloading" | "completed" | "cancelled" | "error";
  errorMessage?: string | null;
}

export const OFFLINE_MODEL_FILES: readonly string[] = [
  "config.json",
  "generation_config.json",
  "tokenizer.json",
  "tokenizer_config.json",
  "onnx/encoder_model_quantized.onnx",
  "onnx/decoder_model_merged_quantized.onnx",
];

export const OFFLINE_LANGUAGE_PACKS: readonly OfflineLanguagePackSpec[] = [
  {
    id: "vi",
    name: "Vietnamese",
    nativeName: "Tiếng Việt",
    langCodes: ["vi"],
    approxSizeMb: 198,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-vi-en", prefix: "" },
    fromEn: { vi: { repo: "Xenova/opus-mt-en-vi", prefix: ">>vie<< " } },
  },
  {
    id: "zh",
    name: "Chinese (Simplified & Traditional)",
    nativeName: "中文 (简体 / 繁體)",
    langCodes: ["zh-CN", "zh-TW"],
    approxSizeMb: 210,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-zh-en", prefix: "" },
    fromEn: {
      "zh-CN": { repo: "Xenova/opus-mt-en-zh", prefix: ">>cmn_Hans<< " },
      "zh-TW": { repo: "Xenova/opus-mt-en-zh", prefix: ">>cmn_Hant<< " },
    },
  },
  {
    id: "ja",
    name: "Japanese",
    nativeName: "日本語",
    langCodes: ["ja"],
    approxSizeMb: 195,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-ja-en", prefix: "" },
    fromEn: { ja: { repo: "Xenova/opus-mt-en-jap", prefix: "" } },
  },
  {
    id: "ko",
    name: "Korean",
    nativeName: "한국어",
    langCodes: ["ko"],
    approxSizeMb: 205,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-ko-en", prefix: "" },
    fromEn: { ko: { repo: "teamwon/opus-mt-en-ko-onnx", prefix: "" } },
  },
  {
    id: "es",
    name: "Spanish",
    nativeName: "Español",
    langCodes: ["es"],
    approxSizeMb: 200,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-es-en", prefix: "" },
    fromEn: { es: { repo: "Xenova/opus-mt-en-es", prefix: "" } },
  },
  {
    id: "fr",
    name: "French",
    nativeName: "Français",
    langCodes: ["fr"],
    approxSizeMb: 198,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-fr-en", prefix: "" },
    fromEn: { fr: { repo: "Xenova/opus-mt-en-fr", prefix: "" } },
  },
  {
    id: "pt",
    name: "Portuguese",
    nativeName: "Português",
    langCodes: ["pt"],
    approxSizeMb: 205,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-ROMANCE-en", prefix: "" },
    fromEn: { pt: { repo: "Xenova/opus-mt-en-ROMANCE", prefix: ">>pt<< " } },
  },
  {
    id: "ru",
    name: "Russian",
    nativeName: "Русский",
    langCodes: ["ru"],
    approxSizeMb: 202,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-ru-en", prefix: "" },
    fromEn: { ru: { repo: "Xenova/opus-mt-en-ru", prefix: "" } },
  },
  {
    id: "id",
    name: "Indonesian",
    nativeName: "Bahasa Indonesia",
    langCodes: ["id"],
    approxSizeMb: 190,
    popular: true,
    toEn: { repo: "Xenova/opus-mt-id-en", prefix: "" },
    fromEn: { id: { repo: "Xenova/opus-mt-en-id", prefix: "" } },
  },
  {
    id: "de",
    name: "German",
    nativeName: "Deutsch",
    langCodes: ["de"],
    approxSizeMb: 196,
    toEn: { repo: "Xenova/opus-mt-de-en", prefix: "" },
    fromEn: { de: { repo: "Xenova/opus-mt-en-de", prefix: "" } },
  },
  {
    id: "it",
    name: "Italian",
    nativeName: "Italiano",
    langCodes: ["it"],
    approxSizeMb: 196,
    toEn: { repo: "Xenova/opus-mt-it-en", prefix: "" },
    fromEn: { it: { repo: "Xenova/opus-mt-en-it", prefix: "" } },
  },
  {
    id: "nl",
    name: "Dutch",
    nativeName: "Nederlands",
    langCodes: ["nl"],
    approxSizeMb: 196,
    toEn: { repo: "Xenova/opus-mt-nl-en", prefix: "" },
    fromEn: { nl: { repo: "Xenova/opus-mt-en-nl", prefix: "" } },
  },
  {
    id: "ar",
    name: "Arabic",
    nativeName: "العربية",
    langCodes: ["ar"],
    approxSizeMb: 202,
    toEn: { repo: "Xenova/opus-mt-ar-en", prefix: "" },
    fromEn: { ar: { repo: "Xenova/opus-mt-en-ar", prefix: ">>ara<< " } },
  },
  {
    id: "th",
    name: "Thai",
    nativeName: "ไทย",
    langCodes: ["th"],
    approxSizeMb: 205,
    toEn: { repo: "Xenova/opus-mt-th-en", prefix: "" },
    fromEn: { th: { repo: "Xenova/opus-mt-en-mul", prefix: ">>tha<< " } },
  },
  {
    id: "lo",
    name: "Lao",
    nativeName: "ລາວ",
    langCodes: ["lo"],
    approxSizeMb: 210,
    toEn: { repo: "Xenova/opus-mt-mul-en", prefix: "" },
    fromEn: { lo: { repo: "Xenova/opus-mt-en-mul", prefix: ">>lao<< " } },
  },
  {
    id: "km",
    name: "Khmer",
    nativeName: "ខ្មែរ",
    langCodes: ["km"],
    approxSizeMb: 210,
    toEn: { repo: "Xenova/opus-mt-mul-en", prefix: "" },
    fromEn: { km: { repo: "Xenova/opus-mt-en-mul", prefix: ">>khm<< " } },
  },
  {
    id: "tr",
    name: "Turkish",
    nativeName: "Türkçe",
    langCodes: ["tr"],
    approxSizeMb: 205,
    toEn: { repo: "Xenova/opus-mt-tr-en", prefix: "" },
    fromEn: { tr: { repo: "Xenova/opus-mt-en-mul", prefix: ">>tur<< " } },
  },
];

export function findPackForLang(langCode: string): OfflineLanguagePackSpec | undefined {
  return OFFLINE_LANGUAGE_PACKS.find((p) => p.langCodes.includes(langCode));
}

/**
 * Lightweight script heuristic when `sourceLang === "auto"` while offline.
 */
export function inferOfflineSourceLang(
  text: string,
  targetLang: string,
  downloadedPackIds: ReadonlySet<string>
): string | null {
  if (/[\uac00-\ud7af\u1100-\u11ff]/.test(text) && downloadedPackIds.has("ko")) {
    return "ko";
  }
  if (/[\u3040-\u30ff]/.test(text) && downloadedPackIds.has("ja")) {
    return "ja";
  }
  if (/[\u4e00-\u9fff]/.test(text) && downloadedPackIds.has("zh")) {
    return "zh-CN";
  }
  if (/[\u0e00-\u0e7f]/.test(text) && downloadedPackIds.has("th")) {
    return "th";
  }
  if (/[\u0e80-\u0eff]/.test(text) && downloadedPackIds.has("lo")) {
    return "lo";
  }
  if (/[\u1780-\u17ff]/.test(text) && downloadedPackIds.has("km")) {
    return "km";
  }
  if (/[\u0600-\u06ff]/.test(text) && downloadedPackIds.has("ar")) {
    return "ar";
  }
  if (/[\u0400-\u04ff]/.test(text) && downloadedPackIds.has("ru")) {
    return "ru";
  }
  if (
    /[ăâđêôơưĂÂĐÊÔƠƯáàảãạấầẩẫậắằẳẵặéèẻẽẹếềểễệíìỉĩịóòỏõọốồổỗộớờởỡợúùủũụứừửữựýỳỷỹỵ]/.test(
      text
    ) &&
    downloadedPackIds.has("vi")
  ) {
    return "vi";
  }
  if (targetLang !== "en") {
    return "en";
  }
  if (downloadedPackIds.has("vi")) {
    return "vi";
  }
  const firstDownloaded = OFFLINE_LANGUAGE_PACKS.find((p) =>
    downloadedPackIds.has(p.id)
  );
  return firstDownloaded ? firstDownloaded.langCodes[0] : null;
}

export interface OfflineRoute {
  steps: ModelSpec[];
  resolvedSourceLang: string;
}

/**
 * Computes the 1-hop (`X -> en` or `en -> Y`) or 2-hop pivot (`X -> en -> Y`)
 * offline model route if all required packs are downloaded.
 */
export function resolveOfflineRoute(
  sourceLang: string,
  targetLang: string,
  text: string,
  downloadedPackIds: ReadonlySet<string>
): OfflineRoute | null {
  const effectiveSource =
    sourceLang === "auto"
      ? inferOfflineSourceLang(text, targetLang, downloadedPackIds)
      : sourceLang;

  if (!effectiveSource || effectiveSource === targetLang) {
    return null;
  }

  if (effectiveSource === "en") {
    const targetPack = findPackForLang(targetLang);
    if (!targetPack || !downloadedPackIds.has(targetPack.id)) {
      return null;
    }
    const spec = targetPack.fromEn[targetLang];
    return spec ? { steps: [spec], resolvedSourceLang: "en" } : null;
  }

  if (targetLang === "en") {
    const srcPack = findPackForLang(effectiveSource);
    if (!srcPack || !downloadedPackIds.has(srcPack.id)) {
      return null;
    }
    return { steps: [srcPack.toEn], resolvedSourceLang: effectiveSource };
  }

  // 2-hop English pivot: source -> en -> target
  const srcPack = findPackForLang(effectiveSource);
  const tgtPack = findPackForLang(targetLang);
  if (
    !srcPack ||
    !tgtPack ||
    !downloadedPackIds.has(srcPack.id) ||
    !downloadedPackIds.has(tgtPack.id)
  ) {
    return null;
  }
  const secondHop = tgtPack.fromEn[targetLang];
  if (!secondHop) {
    return null;
  }
  return {
    steps: [srcPack.toEn, secondHop],
    resolvedSourceLang: effectiveSource,
  };
}
