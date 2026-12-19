import { useTranslation } from "react-i18next";

interface LanguageToggleProps {
  className?: string;
}

export function LanguageToggle({ className = "" }: LanguageToggleProps) {
  const { t, i18n } = useTranslation();
  const current = i18n.resolvedLanguage === "en" ? "en" : "es";
  const next = current === "es" ? "en" : "es";

  return (
    <button
      type="button"
      onClick={() => void i18n.changeLanguage(next)}
      aria-label={t("language.switch")}
      title={t("language.switch")}
      className={`rounded-lg border border-(--color-border) px-2 py-1 text-[11px] font-semibold tracking-wide text-(--color-muted) hover:bg-(--color-surface-muted) ${className}`}
    >
      {current.toUpperCase()}
    </button>
  );
}
