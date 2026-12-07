export interface LanguageOption {
  /** Google Translate / BCP-47 code (e.g. "vi", "en", "pt", "tet", "zh-CN", "ja") */
  code: string;
  /** English display name */
  name: string;
  /** Native display name */
  nativeName: string;
  /** Optional Vietnamese / extra search keywords so Vietnamese users can search naturally */
  keywords?: string;
}

export const AUTO_LANGUAGE_OPTION: LanguageOption = {
  code: "auto",
  name: "Detect language",
  nativeName: "Tự phát hiện ngôn ngữ",
  keywords: "auto detect tu dong phat hien",
};

/**
 * Comprehensive Google Translate language list (~105 languages),
 * including Tetum ("tet"), Vietnamese ("vi"), English ("en"), Portuguese ("pt"),
 * ASEAN, East Asian, European, Middle Eastern, South Asian, and African languages.
 */
export const GOOGLE_LANGUAGES: readonly LanguageOption[] = [
  { code: "af", name: "Afrikaans", nativeName: "Afrikaans", keywords: "nam phi" },
  { code: "sq", name: "Albanian", nativeName: "Shqip", keywords: "albania" },
  { code: "am", name: "Amharic", nativeName: "አማርኛ", keywords: "ethiopia" },
  { code: "ar", name: "Arabic", nativeName: "العربية", keywords: "a rap arap" },
  { code: "hy", name: "Armenian", nativeName: "Հայերեն", keywords: "armenia" },
  { code: "az", name: "Azerbaijani", nativeName: "Azərbaycan", keywords: "azerbaijan" },
  { code: "eu", name: "Basque", nativeName: "Euskara" },
  { code: "be", name: "Belarusian", nativeName: "Беларуская", keywords: "belarus" },
  { code: "bn", name: "Bengali", nativeName: "বাংলা", keywords: "bangladesh bengal" },
  { code: "bs", name: "Bosnian", nativeName: "Bosanski", keywords: "bosnia" },
  { code: "bg", name: "Bulgarian", nativeName: "Български", keywords: "bulgaria bungari" },
  { code: "my", name: "Burmese (Myanmar)", nativeName: "မြန်မာ", keywords: "myanmar miama" },
  { code: "ca", name: "Catalan", nativeName: "Català", keywords: "catalonia" },
  { code: "ceb", name: "Cebuano", nativeName: "Cebuano", keywords: "philippines" },
  { code: "zh-CN", name: "Chinese (Simplified)", nativeName: "中文 (简体)", keywords: "trung quoc tieng trung gian the mandarin" },
  { code: "zh-TW", name: "Chinese (Traditional)", nativeName: "中文 (繁體)", keywords: "trung phan the dai loan hong kong taiwan" },
  { code: "hr", name: "Croatian", nativeName: "Hrvatski", keywords: "croatia" },
  { code: "cs", name: "Czech", nativeName: "Čeština", keywords: "sec tiep khac" },
  { code: "da", name: "Danish", nativeName: "Dansk", keywords: "dan mach" },
  { code: "nl", name: "Dutch", nativeName: "Nederlands", keywords: "ha lan holland" },
  { code: "en", name: "English", nativeName: "English", keywords: "tieng anh my uk us" },
  { code: "eo", name: "Esperanto", nativeName: "Esperanto", keywords: "quoc te ngu" },
  { code: "et", name: "Estonian", nativeName: "Eesti", keywords: "estonia" },
  { code: "tl", name: "Filipino (Tagalog)", nativeName: "Filipino", keywords: "philippines phi" },
  { code: "fi", name: "Finnish", nativeName: "Suomi", keywords: "phan lan" },
  { code: "fr", name: "French", nativeName: "Français", keywords: "tieng phap france" },
  { code: "gl", name: "Galician", nativeName: "Galego" },
  { code: "ka", name: "Georgian", nativeName: "ქართული", keywords: "gruzia georgia" },
  { code: "de", name: "German", nativeName: "Deutsch", keywords: "tieng duc germany" },
  { code: "el", name: "Greek", nativeName: "Ελληνικά", keywords: "hy lap greece" },
  { code: "gu", name: "Gujarati", nativeName: "ગુજરાતી", keywords: "india" },
  { code: "ht", name: "Haitian Creole", nativeName: "Kreyòl Ayisyen", keywords: "haiti" },
  { code: "ha", name: "Hausa", nativeName: "Hausa", keywords: "nigeria" },
  { code: "haw", name: "Hawaiian", nativeName: "ʻŌlelo Hawaiʻi", keywords: "hawaii" },
  { code: "he", name: "Hebrew", nativeName: "עברית", keywords: "do thai israel" },
  { code: "hi", name: "Hindi", nativeName: "हिन्दी", keywords: "an do india" },
  { code: "hmn", name: "Hmong", nativeName: "Hmoob", keywords: "hmong meo" },
  { code: "hu", name: "Hungarian", nativeName: "Magyar", keywords: "hungary hungari" },
  { code: "is", name: "Icelandic", nativeName: "Íslenska", keywords: "iceland bang dao" },
  { code: "ig", name: "Igbo", nativeName: "Igbo" },
  { code: "id", name: "Indonesian", nativeName: "Bahasa Indonesia", keywords: "indonesia indo" },
  { code: "ga", name: "Irish", nativeName: "Gaeilge", keywords: "ireland ai len" },
  { code: "it", name: "Italian", nativeName: "Italiano", keywords: "tieng y italy" },
  { code: "ja", name: "Japanese", nativeName: "日本語", keywords: "tieng nhat nhat ban japan" },
  { code: "jv", name: "Javanese", nativeName: "Basa Jawa", keywords: "java" },
  { code: "kn", name: "Kannada", nativeName: "ಕನ್ನಡ" },
  { code: "kk", name: "Kazakh", nativeName: "Қазақ тілі", keywords: "kazakhstan" },
  { code: "km", name: "Khmer", nativeName: "ខ្មែរ", keywords: "campuchia cambodia kho me" },
  { code: "rw", name: "Kinyarwanda", nativeName: "Ikinyarwanda", keywords: "rwanda" },
  { code: "ko", name: "Korean", nativeName: "한국어", keywords: "tieng han han quoc korea" },
  { code: "ku", name: "Kurdish (Kurmanji)", nativeName: "Kurdî" },
  { code: "ky", name: "Kyrgyz", nativeName: "Кыргызча", keywords: "kyrgyzstan" },
  { code: "lo", name: "Lao", nativeName: "ລາວ", keywords: "tieng lao laos" },
  { code: "la", name: "Latin", nativeName: "Latina", keywords: "la tinh" },
  { code: "lv", name: "Latvian", nativeName: "Latviešu", keywords: "latvia" },
  { code: "lt", name: "Lithuanian", nativeName: "Lietuvių", keywords: "lithuania litva" },
  { code: "lb", name: "Luxembourgish", nativeName: "Lëtzebuergesch", keywords: "luxembourg" },
  { code: "mk", name: "Macedonian", nativeName: "Македонски", keywords: "macedonia" },
  { code: "mg", name: "Malagasy", nativeName: "Malagasy", keywords: "madagascar" },
  { code: "ms", name: "Malay", nativeName: "Bahasa Melayu", keywords: "malaysia ma lai" },
  { code: "ml", name: "Malayalam", nativeName: "മലയാളം" },
  { code: "mt", name: "Maltese", nativeName: "Malti", keywords: "malta" },
  { code: "mi", name: "Maori", nativeName: "Māori", keywords: "new zealand" },
  { code: "mr", name: "Marathi", nativeName: "मराठी" },
  { code: "mn", name: "Mongolian", nativeName: "Монгол", keywords: "mong co mongolia" },
  { code: "ne", name: "Nepali", nativeName: "नेपाली", keywords: "nepal" },
  { code: "no", name: "Norwegian", nativeName: "Norsk", keywords: "na uy norway" },
  { code: "ny", name: "Nyanja (Chichewa)", nativeName: "Chichewa" },
  { code: "or", name: "Odia (Oriya)", nativeName: "ଓଡ଼ିଆ" },
  { code: "ps", name: "Pashto", nativeName: "پښتو", keywords: "afghanistan" },
  { code: "fa", name: "Persian", nativeName: "فارسی", keywords: "ba tu iran farsi" },
  { code: "pl", name: "Polish", nativeName: "Polski", keywords: "ba lan poland" },
  { code: "pt", name: "Portuguese", nativeName: "Português", keywords: "bo dao nha timor brazil portugal" },
  { code: "pa", name: "Punjabi", nativeName: "ਪੰਜਾਬੀ" },
  { code: "ro", name: "Romanian", nativeName: "Română", keywords: "rumani romania" },
  { code: "ru", name: "Russian", nativeName: "Русский", keywords: "tieng nga russia" },
  { code: "sm", name: "Samoan", nativeName: "Gagana Sāmoa", keywords: "samoa" },
  { code: "gd", name: "Scots Gaelic", nativeName: "Gàidhlig", keywords: "scotland" },
  { code: "sr", name: "Serbian", nativeName: "Српски", keywords: "serbia" },
  { code: "st", name: "Sesotho", nativeName: "Sesotho" },
  { code: "sn", name: "Shona", nativeName: "ChiShona", keywords: "zimbabwe" },
  { code: "sd", name: "Sindhi", nativeName: "سنڌي" },
  { code: "si", name: "Sinhala", nativeName: "සිංහල", keywords: "sri lanka" },
  { code: "sk", name: "Slovak", nativeName: "Slovenčina", keywords: "slovakia" },
  { code: "sl", name: "Slovenian", nativeName: "Slovenščina", keywords: "slovenia" },
  { code: "so", name: "Somali", nativeName: "Soomaali", keywords: "somalia" },
  { code: "es", name: "Spanish", nativeName: "Español", keywords: "tay ban nha spain mexico" },
  { code: "su", name: "Sundanese", nativeName: "Basa Sunda" },
  { code: "sw", name: "Swahili", nativeName: "Kiswahili", keywords: "kenya tanzania" },
  { code: "sv", name: "Swedish", nativeName: "Svenska", keywords: "thuy dien sweden" },
  { code: "tg", name: "Tajik", nativeName: "Тоҷикӣ", keywords: "tajikistan" },
  { code: "ta", name: "Tamil", nativeName: "தமிழ்", keywords: "singapore india" },
  { code: "tt", name: "Tatar", nativeName: "Татар" },
  { code: "te", name: "Telugu", nativeName: "తెలుగు" },
  { code: "tet", name: "Tetum", nativeName: "Tetun", keywords: "timor leste dili dong timor" },
  { code: "th", name: "Thai", nativeName: "ไทย", keywords: "tieng thai thai lan thailand" },
  { code: "bo", name: "Tibetan", nativeName: "བོད་སྐད་", keywords: "tay tang tibet" },
  { code: "tr", name: "Turkish", nativeName: "Türkçe", keywords: "tho nhi ky turkey" },
  { code: "tk", name: "Turkmen", nativeName: "Türkmençe" },
  { code: "uk", name: "Ukrainian", nativeName: "Українська", keywords: "ukraina ukraine" },
  { code: "ur", name: "Urdu", nativeName: "اردو", keywords: "pakistan" },
  { code: "ug", name: "Uyghur", nativeName: "ئۇيغۇرچە" },
  { code: "uz", name: "Uzbek", nativeName: "Oʻzbek", keywords: "uzbekistan" },
  { code: "vi", name: "Vietnamese", nativeName: "Tiếng Việt", keywords: "viet nam vietnam vn" },
  { code: "cy", name: "Welsh", nativeName: "Cymraeg", keywords: "wales" },
  { code: "xh", name: "Xhosa", nativeName: "isiXhosa" },
  { code: "yi", name: "Yiddish", nativeName: "ייִדיש" },
  { code: "yo", name: "Yoruba", nativeName: "Yorùbá" },
  { code: "zu", name: "Zulu", nativeName: "isiZulu" },
];

export const POPULAR_LANGUAGES: readonly string[] = [
  "vi",
  "en",
  "zh-CN",
  "ja",
  "ko",
  "es",
  "fr",
  "pt",
  "ru",
  "id",
];

export const DEFAULT_RECENT_LANGUAGES: string[] = [...POPULAR_LANGUAGES];

const LEGACY_MAP: Record<string, string> = {
  auto: "auto",
  Auto: "auto",
  vi: "vi",
  Vi: "vi",
  en: "en",
  En: "en",
  pt: "pt",
  Pt: "pt",
  tet: "tet",
  Tet: "tet",
  "zh-cn": "zh-CN",
  "zh-tw": "zh-TW",
};

const LANGUAGE_BY_CODE = new Map<string, LanguageOption>(
  [AUTO_LANGUAGE_OPTION, ...GOOGLE_LANGUAGES].map((item) => [item.code, item])
);

const LOWER_CODE_MAP = new Map<string, string>(
  [AUTO_LANGUAGE_OPTION, ...GOOGLE_LANGUAGES].map((item) => [
    item.code.toLowerCase(),
    item.code,
  ])
);

export function normalizeLanguageCode(
  raw: string | undefined | null,
  allowAuto: boolean
): string {
  const trimmed = (raw ?? "").trim();
  if (!trimmed) {
    return allowAuto ? "vi" : "en";
  }
  const mapped =
    LEGACY_MAP[trimmed] ?? LOWER_CODE_MAP.get(trimmed.toLowerCase()) ?? trimmed;
  if (mapped === "auto" && !allowAuto) {
    return "en";
  }
  return LANGUAGE_BY_CODE.has(mapped) ? mapped : allowAuto ? "vi" : "en";
}

export function getLanguageOption(code: string): LanguageOption {
  const normalized = normalizeLanguageCode(code, true);
  return (
    LANGUAGE_BY_CODE.get(normalized) ?? {
      code: normalized,
      name: normalized.toUpperCase(),
      nativeName: normalized.toUpperCase(),
    }
  );
}

export function getLanguageDisplayLabel(code: string): string {
  const opt = getLanguageOption(code);
  if (opt.code === "auto") {
    return "Auto Detect";
  }
  if (opt.nativeName && opt.nativeName.toLowerCase() !== opt.name.toLowerCase()) {
    return `${opt.name} (${opt.nativeName})`;
  }
  return `${opt.name} (${opt.code.toUpperCase()})`;
}

export function getLanguageShortButtonLabel(code: string): string {
  const opt = getLanguageOption(code);
  if (opt.code === "auto") {
    return "Auto Detect";
  }
  return `${opt.name} • ${opt.code.toUpperCase()}`;
}

function stripDiacritics(value: string): string {
  return value
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/đ/g, "d")
    .replace(/Đ/g, "D")
    .toLowerCase();
}

export function searchLanguages(
  query: string,
  includeAuto: boolean
): LanguageOption[] {
  const base = includeAuto
    ? [AUTO_LANGUAGE_OPTION, ...GOOGLE_LANGUAGES]
    : [...GOOGLE_LANGUAGES];
  const q = stripDiacritics(query.trim());
  if (!q) {
    return base;
  }
  return base.filter((lang) => {
    const codeMatch = lang.code.toLowerCase().includes(q);
    const nameMatch = stripDiacritics(lang.name).includes(q);
    const nativeMatch = stripDiacritics(lang.nativeName).includes(q);
    const keywordMatch = lang.keywords
      ? stripDiacritics(lang.keywords).includes(q)
      : false;
    return codeMatch || nameMatch || nativeMatch || keywordMatch;
  });
}

export function pushRecentLanguage(
  recent: readonly string[],
  code: string,
  maxItems = 10
): string[] {
  const normalized = normalizeLanguageCode(code, false);
  if (normalized === "auto") {
    return [...recent];
  }
  const deduped = [
    normalized,
    ...recent
      .map((c) => normalizeLanguageCode(c, false))
      .filter((c) => c !== normalized && c !== "auto"),
  ];
  return deduped.slice(0, maxItems);
}
