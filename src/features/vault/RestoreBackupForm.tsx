import type { SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import type { RestoreMethod } from "@/types";

interface RestoreBackupFormProps {
  backupFile: File | null;
  onBackupFileChange: (file: File | null) => void;
  restoreMethod: RestoreMethod;
  onRestoreMethodChange: (method: RestoreMethod) => void;
  secret: string;
  onSecretChange: (secret: string) => void;
  newPin: string;
  onNewPinChange: (pin: string) => void;
  busy: boolean;
  error: string | null;
  onSubmit: (event: SubmitEvent<HTMLFormElement>) => void;
  onBack: () => void;
}

export function RestoreBackupForm({
  backupFile,
  onBackupFileChange,
  restoreMethod,
  onRestoreMethodChange,
  secret,
  onSecretChange,
  newPin,
  onNewPinChange,
  busy,
  error,
  onSubmit,
  onBack,
}: RestoreBackupFormProps) {
  const { t } = useTranslation();

  return (
    <form
      onSubmit={onSubmit}
      className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
    >
      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("vault.restoreFile")}
        <input
          type="file"
          accept=".zip,application/zip"
          onChange={(e) => onBackupFileChange(e.target.files?.[0] ?? null)}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm"
        />
        {backupFile && (
          <span className="text-xs font-normal text-(--color-muted)">
            {backupFile.name}
          </span>
        )}
      </label>

      <div className="space-y-2">
        <span className="text-sm font-medium">{t("vault.restoreMethod")}</span>
        <div className="flex gap-4 text-sm">
          <label className="flex items-center gap-2">
            <input
              type="radio"
              name="restore-method"
              checked={restoreMethod === "pin"}
              onChange={() => onRestoreMethodChange("pin")}
              className="accent-(--color-primary)"
            />
            {t("vault.restoreWithPin")}
          </label>
          <label className="flex items-center gap-2">
            <input
              type="radio"
              name="restore-method"
              checked={restoreMethod === "phrase"}
              onChange={() => onRestoreMethodChange("phrase")}
              className="accent-(--color-primary)"
            />
            {t("vault.restoreWithPhrase")}
          </label>
        </div>
      </div>

      <label className="flex flex-col gap-1 text-sm font-medium">
        {restoreMethod === "pin" ? t("vault.pin") : t("vault.recoveryPhrase")}
        {restoreMethod === "phrase" ? (
          <textarea
            required
            rows={3}
            value={secret}
            onChange={(e) => onSecretChange(e.target.value)}
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm font-normal"
          />
        ) : (
          <input
            type="password"
            inputMode="numeric"
            required
            value={secret}
            onChange={(e) => onSecretChange(e.target.value)}
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
          />
        )}
      </label>

      {restoreMethod === "phrase" && (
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
      )}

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
        {busy ? t("vault.working") : t("vault.restoreAction")}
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
