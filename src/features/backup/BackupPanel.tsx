import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Fingerprint, Key, Save } from "lucide-react";
import {
  commandErrorMessage,
  createBackup,
  disableBiometricUnlock,
  enableBiometricUnlock,
  platformInfo,
  regenerateRecoveryPhrase,
} from "@/lib/commands";
import type { BackupResult, PlatformInfo } from "@/types";

export function BackupPanel() {
  const { t } = useTranslation();
  const [backupBusy, setBackupBusy] = useState(false);
  const [backup, setBackup] = useState<BackupResult | null>(null);
  const [phraseBusy, setPhraseBusy] = useState(false);
  const [phrase, setPhrase] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const [biometricBusy, setBiometricBusy] = useState(false);
  const [biometricStatus, setBiometricStatus] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void platformInfo()
      .then((info) => {
        if (!cancelled) setPlatform(info);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const handleBackup = async () => {
    setError(null);
    setBackup(null);
    setBackupBusy(true);
    try {
      setBackup(await createBackup());
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBackupBusy(false);
    }
  };

  const handleRegenerate = async () => {
    if (!window.confirm(t("backup.regenerateConfirm"))) return;
    setError(null);
    setPhrase(null);
    setPhraseBusy(true);
    try {
      setPhrase(await regenerateRecoveryPhrase());
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setPhraseBusy(false);
    }
  };

  const handleBiometric = async (enable: boolean) => {
    setError(null);
    setBiometricStatus(null);
    setBiometricBusy(true);
    try {
      if (enable) {
        await enableBiometricUnlock();
        setBiometricStatus(t("backup.biometricEnabled"));
      } else {
        await disableBiometricUnlock();
        setBiometricStatus(t("backup.biometricDisabled"));
      }
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBiometricBusy(false);
    }
  };

  const words = phrase?.split(" ") ?? [];

  return (
    <section className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
      <h2 className="flex items-center gap-2 text-lg font-semibold">
        <Save className="size-5" aria-hidden="true" />
        {t("backup.title")}
      </h2>
      <p className="text-sm text-(--color-muted)">{t("backup.subtitle")}</p>

      <div className="space-y-2">
        <button
          type="button"
          onClick={() => void handleBackup()}
          disabled={backupBusy}
          className="w-full rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
        >
          {backupBusy ? t("backup.creating") : t("backup.create")}
        </button>
        {backup && (
          <div
            role="status"
            className="space-y-1 rounded-xl border border-(--color-success-border) bg-(--color-success-soft) p-3 text-xs text-(--color-success-text)"
          >
            <p className="font-medium">{t("backup.created")}</p>
            <p className="break-all">{backup.path}</p>
            <p className="text-(--color-success)">
              {t("export.size", {
                kb: Math.max(1, Math.round(backup.sizeBytes / 1024)),
              })}
            </p>
          </div>
        )}
      </div>

      <div className="space-y-2 border-t border-(--color-border) pt-4">
        <button
          type="button"
          onClick={() => void handleRegenerate()}
          disabled={phraseBusy}
          className="flex w-full items-center justify-center gap-2 rounded-xl border border-(--color-border) py-2.5 text-sm font-medium disabled:opacity-50"
        >
          <Key className="size-4" aria-hidden="true" />
          {phraseBusy ? t("backup.generatingPhrase") : t("backup.regenerate")}
        </button>

        {phrase && (
          <div className="space-y-2">
            <p className="text-xs font-medium">{t("backup.phraseTitle")}</p>
            <ol className="grid grid-cols-3 gap-2 rounded-xl border border-(--color-border) p-3 text-sm">
              {words.map((word, index) => (
                <li
                  key={`${word}-${index}`}
                  className="rounded-lg bg-(--color-surface-muted) px-2 py-1.5 text-center font-mono text-xs"
                >
                  <span className="mr-1 text-(--color-muted)">
                    {index + 1}.
                  </span>
                  {word}
                </li>
              ))}
            </ol>
            <p className="rounded-xl border border-(--color-warning-border) bg-(--color-warning-soft) p-3 text-xs text-(--color-warning-text)">
              {t("backup.phraseWarning")}
            </p>
          </div>
        )}
      </div>

      {platform?.keystoreAvailable &&
        platform.biometricUnlockPolicy !== "disabled" && (
        <div className="space-y-2 border-t border-(--color-border) pt-4">
          <p className="flex items-center gap-1.5 text-sm font-medium">
            <Fingerprint className="size-4" aria-hidden="true" />
            {t("backup.biometricTitle")}
          </p>
          <p className="text-xs text-(--color-muted)">
            {t("backup.biometricHint")}
          </p>
          <div className="flex gap-2">
            <button
              type="button"
              disabled={biometricBusy}
              onClick={() => void handleBiometric(true)}
              className="flex-1 rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
            >
              {biometricBusy
                ? t("backup.biometricWorking")
                : t("backup.biometricEnable")}
            </button>
            <button
              type="button"
              disabled={biometricBusy}
              onClick={() => void handleBiometric(false)}
              className="flex-1 rounded-xl border border-(--color-border) py-2.5 text-sm font-medium disabled:opacity-50"
            >
              {t("backup.biometricDisable")}
            </button>
          </div>
          {biometricStatus && (
            <p role="status" className="text-xs text-(--color-success)">
              {biometricStatus}
            </p>
          )}
        </div>
      )}

      {error && (
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}
    </section>
  );
}
