import { useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { FileText, Share2, ShieldAlert } from "lucide-react";
import {
  commandErrorMessage,
  exportReportPdf,
  platformInfo,
  shareReportPdf,
} from "@/lib/commands";
import { monthRange, todayLocalISO } from "@/lib/date";
import type {
  ExportReportResult,
  ExportReportSections,
  PlatformInfo,
} from "@/types";

const SECTION_KEYS: Array<{
  key: keyof ExportReportSections;
  labelKey: string;
}> = [
  { key: "medications", labelKey: "export.medications" },
  { key: "adherence", labelKey: "export.adherence" },
  { key: "measurements", labelKey: "export.measurements" },
  { key: "notes", labelKey: "export.notes" },
];

export function ExportReport() {
  const { t } = useTranslation();
  const initialRange = monthRange(new Date());
  const [from, setFrom] = useState(initialRange.from);
  const [to, setTo] = useState(todayLocalISO());
  const [sections, setSections] = useState<ExportReportSections>({
    medications: true,
    adherence: true,
    measurements: true,
    notes: true,
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ExportReportResult | null>(null);
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const [sharing, setSharing] = useState(false);
  const [shareStatus, setShareStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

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

  const handleShare = async (path: string) => {
    setShareStatus(null);
    setSharing(true);
    try {
      await shareReportPdf(path, t("export.shareTitle"));
      setShareStatus({ kind: "success", text: t("export.shared") });
    } catch (err) {
      setShareStatus({ kind: "error", text: commandErrorMessage(err) });
    } finally {
      setSharing(false);
    }
  };

  const toggleSection = (key: keyof ExportReportSections) => {
    setSections((prev) => ({ ...prev, [key]: !prev[key] }));
  };

  const handleSubmit = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    setError(null);
    setResult(null);
    setShareStatus(null);
    if (!Object.values(sections).some(Boolean)) {
      setError(t("export.emptySections"));
      return;
    }
    if (to < from) {
      setError(t("export.invalidRange"));
      return;
    }
    setBusy(true);
    try {
      const exported = await exportReportPdf({ from, to, sections });
      setResult(exported);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-4">
      <div className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <h2 className="flex items-center gap-2 text-lg font-semibold">
          <FileText className="size-5" aria-hidden="true" />
          {t("export.title")}
        </h2>
        <p className="text-sm text-(--color-muted)">{t("export.subtitle")}</p>

        <form onSubmit={handleSubmit} className="space-y-4">
          <div className="grid grid-cols-2 gap-3">
            <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
              {t("export.from")}
              <input
                type="date"
                required
                value={from}
                onChange={(e) => setFrom(e.target.value)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm text-(--color-text)"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
              {t("export.to")}
              <input
                type="date"
                required
                value={to}
                onChange={(e) => setTo(e.target.value)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm text-(--color-text)"
              />
            </label>
          </div>

          <fieldset className="space-y-2">
            <legend className="text-sm font-medium">
              {t("export.sections")}
            </legend>
            {SECTION_KEYS.map(({ key, labelKey }) => (
              <label
                key={key}
                className="flex items-center gap-2 text-sm text-(--color-text)"
              >
                <input
                  type="checkbox"
                  checked={sections[key]}
                  onChange={() => toggleSection(key)}
                  className="size-4 accent-(--color-primary)"
                />
                {t(labelKey)}
              </label>
            ))}
          </fieldset>

          <div className="flex items-start gap-2 rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-900">
            <ShieldAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <p>{t("export.warning")}</p>
          </div>

          {error && (
            <p role="alert" className="text-sm text-red-600">
              {error}
            </p>
          )}

          <button
            type="submit"
            disabled={busy}
            className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-white disabled:opacity-50"
          >
            {busy ? t("export.generating") : t("export.generate")}
          </button>
        </form>

        {result && (
          <div
            role="status"
            className="space-y-1 rounded-xl border border-green-200 bg-green-50 p-3 text-xs text-green-900"
          >
            <p className="font-medium">{t("export.success")}</p>
            <p className="break-all">{result.path}</p>
            <p className="text-green-700">
              {t("export.size", {
                kb: Math.max(1, Math.round(result.sizeBytes / 1024)),
              })}
            </p>
            {platform?.shareAvailable && (
              <button
                type="button"
                disabled={sharing}
                onClick={() => void handleShare(result.path)}
                className="mt-2 flex w-full items-center justify-center gap-2 rounded-xl bg-green-700 py-2.5 text-sm font-medium text-white disabled:opacity-50"
              >
                <Share2 className="size-4" aria-hidden="true" />
                {sharing ? t("export.sharing") : t("export.share")}
              </button>
            )}
            {shareStatus && (
              <p
                className={
                  shareStatus.kind === "error"
                    ? "text-red-600"
                    : "text-green-800"
                }
              >
                {shareStatus.text}
              </p>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
