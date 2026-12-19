import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import en from "../../locales/en.json";
import es from "../../locales/es.json";

const STORAGE_KEY = "miscontroles.language";

function storedLanguage(): string {
  try {
    const value = window.localStorage.getItem(STORAGE_KEY);
    return value === "en" || value === "es" ? value : "es";
  } catch {
    return "es";
  }
}

const initialLanguage = storedLanguage();

void i18n.use(initReactI18next).init({
  resources: {
    es: { translation: es },
    en: { translation: en },
  },
  lng: initialLanguage,
  fallbackLng: "es",
  interpolation: { escapeValue: false },
});

function syncDocumentLanguage(language: string) {
  if (typeof document !== "undefined") {
    document.documentElement.lang = language;
  }
}

syncDocumentLanguage(initialLanguage);
i18n.on("languageChanged", (language) => {
  syncDocumentLanguage(language);
  try {
    window.localStorage.setItem(STORAGE_KEY, language);
  } catch {
    // Sin almacenamiento disponible: el idioma aplica solo a esta sesión.
  }
});

export default i18n;
