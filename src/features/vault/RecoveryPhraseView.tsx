import { useTranslation } from "react-i18next";
import { Fingerprint } from "lucide-react";

interface RecoveryPhraseViewProps {
  phrase: string;
  confirmed: boolean;
  onConfirmedChange: (confirmed: boolean) => void;
  busy: boolean;
  error: string | null;
  biometricAllowed: boolean;
  onContinue: (enableBiometric: boolean) => void;
}

export function RecoveryPhraseView({
  phrase,
  confirmed,
  onConfirmedChange,
  busy,
  error,
  biometricAllowed,
  onContinue,
}: RecoveryPhraseViewProps) {
  const { t } = useTranslation();
  const words = phrase.split(" ");

  return (
    <>
      <ol className="grid grid-cols-3 gap-2 rounded-2xl border border-(--color-border) bg-(--color-surface) p-3 text-sm">
        {words.map((word, index) => (
          <li
            key={`${word}-${index}`}
            className="rounded-lg bg-(--color-surface-muted) px-2 py-1.5 text-center font-mono text-xs"
          >
            <span className="mr-1 text-(--color-muted)">{index + 1}.</span>
            {word}
          </li>
        ))}
      </ol>

      <div className="rounded-xl border border-(--color-warning-border) bg-(--color-warning-soft) p-3 text-xs text-(--color-warning-text)">
        {t("vault.phraseWarning")}
      </div>

      <label className="flex items-start gap-2 text-sm">
        <input
          type="checkbox"
          checked={confirmed}
          onChange={(e) => onConfirmedChange(e.target.checked)}
          className="mt-0.5 size-4 accent-(--color-primary)"
        />
        {t("vault.phraseConfirm")}
      </label>

      {error && (
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}

      {biometricAllowed && (
        <button
          type="button"
          disabled={!confirmed || busy}
          onClick={() => onContinue(true)}
          className="flex w-full items-center justify-center gap-2 rounded-xl border border-(--color-primary) py-3 font-medium disabled:opacity-50"
        >
          <Fingerprint className="size-4" aria-hidden="true" />
          {busy ? t("vault.working") : t("vault.enableBiometricAndContinue")}
        </button>
      )}

      <button
        type="button"
        disabled={!confirmed || busy}
        onClick={() => onContinue(false)}
        className={`w-full rounded-xl py-3 font-medium disabled:opacity-50 ${
          biometricAllowed
            ? "border border-(--color-border)"
            : "bg-(--color-primary) text-(--color-primary-foreground)"
        }`}
      >
        {t("vault.continue")}
      </button>
    </>
  );
}
