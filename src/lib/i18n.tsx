import { createContext, useContext, useEffect, type ReactNode } from "react";
import type { AppLanguage } from "../types";
import { PL_DICTIONARY } from "./i18n.pl";

export const LANGUAGE_OPTIONS: { id: AppLanguage; label: string; native: string }[] = [
  { id: "fr", label: "Français", native: "FR" },
  { id: "en", label: "English", native: "EN" },
  { id: "es", label: "Español", native: "ES" },
  { id: "de", label: "Deutsch", native: "DE" },
  { id: "pl", label: "Polski", native: "PL" },
];

export const LOCALE_BY_LANG: Record<AppLanguage, string> = {
  fr: "fr-FR",
  en: "en-US",
  es: "es-ES",
  de: "de-DE",
  pl: "pl-PL",
};

let activeLang: AppLanguage = "fr";

export function normalizeLang(raw?: string | null): AppLanguage {
  if (raw === "en" || raw === "es" || raw === "de" || raw === "pl") return raw;
  return "fr";
}

export function getActiveLanguage(): AppLanguage {
  return activeLang;
}

export function setActiveLanguage(lang: AppLanguage) {
  activeLang = normalizeLang(lang);
}

export function pickText(
  lang: AppLanguage,
  fr: string,
  en: string,
  es?: string,
  de?: string,
  pl?: string
): string {
  switch (lang) {
    case "pl":
      return pl ?? PL_DICTIONARY[en] ?? en;
    case "en":
      return en;
    case "es":
      return es ?? en;
    case "de":
      return de ?? en;
    default:
      return fr;
  }
}

export type PickFn = (
  fr: string,
  en: string,
  es?: string,
  de?: string,
  pl?: string
) => string;

interface I18nContextValue {
  lang: AppLanguage;
  locale: string;
  pick: PickFn;
}

const I18nContext = createContext<I18nContextValue>({
  lang: "fr",
  locale: "fr-FR",
  pick: (fr) => fr,
});

export function I18nProvider({
  language,
  children,
}: {
  language?: string | null;
  children: ReactNode;
}) {
  const lang = normalizeLang(language);
  setActiveLanguage(lang);

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const value: I18nContextValue = {
    lang,
    locale: LOCALE_BY_LANG[lang],
    pick: (fr, en, es, de, pl) => pickText(lang, fr, en, es, de, pl),
  };

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
