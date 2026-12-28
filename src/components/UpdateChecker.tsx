import { useState } from "react";
import { useTranslation } from "react-i18next";
import { RefreshCw } from "lucide-react";
import {
  checkForUpdate,
  commandErrorMessage,
  openReleasePage,
} from "@/lib/commands";
import type { UpdateCheckResult } from "@/types";

export function UpdateChecker() {
  const { t } = useTranslation();
  const [checking, setChecking] = useState(false);
  const [opening, setOpening] = useState(false);
  const [result, setResult] = useState<UpdateCheckResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleCheck = async () => {
    setChecking(true);
    setError(null);
    setResult(null);
    try {
      setResult(await checkForUpdate());
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setChecking(false);
    }
  };

  const handleOpenRelease = async () => {
    if (!result?.releaseUrl) return;
    setOpening(true);
    setError(null);
    try {
      await openReleasePage(result.releaseUrl);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setOpening(false);
    }
  };

  return (
    <div className="space-y-1.5">
      <button
        type="button"
        disabled={checking}
        onClick={() => void handleCheck()}
        className="flex w-full items-center justify-center gap-1.5 rounded-xl border border-(--color-border) px-2.5 py-2 text-xs text-(--color-muted) disabled:opacity-50"
      >
        <RefreshCw
          className={`size-3.5 ${checking ? "animate-spin" : ""}`}
          aria-hidden="true"
        />
        {checking ? t("updates.checking") : t("updates.check")}
      </button>

      {result && !result.updateAvailable && (
        <p role="status" className="text-[11px] text-(--color-muted)">
          {t("updates.upToDate", { version: result.currentVersion })}
        </p>
      )}

      {result?.updateAvailable && (
        <div role="status" className="space-y-1 text-[11px]">
          <p className="text-(--color-text)">
            {t("updates.available", { version: result.latestVersion })}
          </p>
          <button
            type="button"
            disabled={opening}
            onClick={() => void handleOpenRelease()}
            className="font-medium text-(--color-primary) underline underline-offset-2 disabled:opacity-50"
          >
            {t("updates.openRelease")}
          </button>
        </div>
      )}

      {error && (
        <p role="alert" className="text-[11px] text-(--color-danger)">
          {error}
        </p>
      )}
    </div>
  );
}
