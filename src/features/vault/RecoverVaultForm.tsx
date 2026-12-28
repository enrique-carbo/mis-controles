import type { SubmitEvent } from "react";
import { useTranslation } from "react-i18next";

interface RecoverVaultFormProps {
  phrase: string;
  onPhraseChange: (phrase: string) => void;
  newPin: string;
  onNewPinChange: (pin: string) => void;
  busy: boolean;
  error: string | null;
  onSubmit: (event: SubmitEvent<HTMLFormElement>) => void;
  onBack: () => void;
}

export function RecoverVaultForm({
  phrase,
  onPhraseChange,
  newPin,
  onNewPinChange,
  busy,
  error,
  onSubmit,
  onBack,
}: RecoverVaultFormProps) {
  const { t } = useTranslation();

  return (
    <form
      onSubmit={onSubmit}
      className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
    >
      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("vault.recoveryPhrase")}
        <textarea
          required
          rows={3}
          value={phrase}
          onChange={(e) => onPhraseChange(e.target.value)}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm font-normal"
        />
      </label>
      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("vault.newPin")}
        <input
          type="password"
          inputMode="numeric"
          required
          minLength={6}
          value={newPin}
          onChange={(e) => onNewPinChange(e.target.value)}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
        />
      </label>

      {error && (
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}

      <button
        type="submit"
        disabled={busy}
        className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-(--color-primary-foreground) disabled:opacity-50"
      >
        {busy ? t("vault.working") : t("vault.recoverAction")}
      </button>

      <button
        type="button"
        onClick={onBack}
        className="w-full text-center text-xs text-(--color-muted)"
      >
        {t("vault.back")}
      </button>
    </form>
  );
}
