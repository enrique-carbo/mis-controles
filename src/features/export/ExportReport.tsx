import { useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { FileText, Share2, ShieldAlert } from "lucide-react";
import {
  commandErrorMessage,
  exportReport,
  platformInfo,
  shareReportMarkdown,
  shareReportPdf,
} from "@/lib/commands";
import { monthRange, todayLocalISO } from "@/lib/date";
import type {
  ExportReportResult,
  ExportReportSections,
  PlatformInfo,
  ReportLanguage,
} from "@/types";

const SECTION_KEYS: Array<{
  key: keyof ExportReportSections;
  labelKey: string;
}> = [
  { key: "medications", labelKey: "export.medications" },
  { key: "adherence", labelKey: "export.adherence" },
  { key: "measurements", labelKey: "export.measurements" },
  { key: "trends", labelKey: "export.trends" },
  { key: "notes", labelKey: "export.notes" },
];

type ExportKind = "pdf" | "markdown";

export function ExportReport() {
  const { t, i18n } = useTranslation();
  const uiLanguage: ReportLanguage = i18n.resolvedLanguage === "en" ? "en" : "es";
  const initialRange = monthRange(new Date());
  const [from, setFrom] = useState(initialRange.from);
  const [to, setTo] = useState(todayLocalISO());
  const [reportLanguage, setReportLanguage] =
    useState<ReportLanguage>(uiLanguage);
  const [languageTouched, setLanguageTouched] = useState(false);
  const [sections, setSections] = useState<ExportReportSections>({
    medications: true,
    adherence: true,
    measurements: true,
    trends: true,
    notes: true,
  });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ExportReportResult | null>(null);
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const [sharing, setSharing] = useState<ExportKind | null>(null);
  const [shareStatus, setShareStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  useEffect(() => {
    if (!languageTouched) {
      setReportLanguage(uiLanguage);
    }
  }, [uiLanguage, languageTouched]);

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

  const handleShare = async (kind: ExportKind) => {
    if (!result) return;
    setShareStatus(null);
    setSharing(kind);
    try {
      if (kind === "pdf") {
        await shareReportPdf(result.pdf.path, t("export.shareTitle"));
      } else {
        await shareReportMarkdown(result.markdown.path, t("export.shareTitle"));
      }
      setShareStatus({
        kind: "success",
        text: t(
          kind === "pdf" ? "export.sharedPdf" : "export.sharedMarkdown",
        ),
      });
    } catch (err) {
      setShareStatus({ kind: "error", text: commandErrorMessage(err) });
    } finally {
      setSharing(null);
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
      const exported = await exportReport({
        from,
        to,
        sections,
        language: reportLanguage,
      });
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

          <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
            {t("export.reportLanguage")}
            <select
              value={reportLanguage}
              onChange={(e) => {
                setReportLanguage(e.target.value as ReportLanguage);
                setLanguageTouched(true);
              }}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm text-(--color-text)"
            >
              <option value="es">{t("export.languageEs")}</option>
              <option value="en">{t("export.languageEn")}</option>
            </select>
          </label>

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

          <div className="flex items-start gap-2 rounded-xl border border-(--color-warning-border) bg-(--color-warning-soft) p-3 text-xs text-(--color-warning-text)">
            <ShieldAlert className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <p>{t("export.warning")}</p>
          </div>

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
            {busy ? t("export.generating") : t("export.generate")}
          </button>
        </form>

        {result && (
          <div
            role="status"
            className="space-y-2 rounded-xl border border-(--color-success-border) bg-(--color-success-soft) p-3 text-xs text-(--color-success-text)"
          >
            <p className="font-medium">{t("export.success")}</p>
            {(["pdf", "markdown"] as const).map((kind) => {
              const file = kind === "pdf" ? result.pdf : result.markdown;
              const labelKey =
                kind === "pdf" ? "export.pdfLabel" : "export.markdownLabel";
              const shareLabelKey =
                kind === "pdf" ? "export.sharePdf" : "export.shareMarkdown";
              return (
                <div
                  key={kind}
                  className="space-y-1 rounded-lg border border-(--color-success-border) bg-(--color-surface-raised) p-2"
                >
                  <p className="font-medium">{t(labelKey)}</p>
                  <p className="break-all">{file.path}</p>
                  <p className="text-(--color-success)">
                    {t("export.size", {
                      kb: Math.max(1, Math.round(file.sizeBytes / 1024)),
                    })}
                  </p>
                  {platform?.shareAvailable && (
                    <button
                      type="button"
                      disabled={sharing !== null}
                      onClick={() => void handleShare(kind)}
                      className="mt-1 flex w-full items-center justify-center gap-2 rounded-xl bg-green-700 py-2.5 text-sm font-medium text-white disabled:opacity-50"
                    >
                      <Share2 className="size-4" aria-hidden="true" />
                      {sharing === kind
                        ? t("export.sharing")
                        : t(shareLabelKey)}
                    </button>
                  )}
                </div>
              );
            })}
            {shareStatus && (
              <p
                className={
                  shareStatus.kind === "error"
                    ? "text-(--color-danger)"
                    : "text-(--color-success-strong)"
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
