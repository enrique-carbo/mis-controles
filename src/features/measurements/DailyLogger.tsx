import { useMemo, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { Plus } from "lucide-react";
import { CATEGORIES, CLINICAL_VARIABLES } from "@/config/variables";
import type { MeasurementEntryInput, MeasurementLogInput } from "@/types";
import { buildMeasurementSnapshot } from "./snapshot";

type FormValues = Record<string, number | Record<string, number> | undefined>;

interface DailyLoggerProps {
  onSubmit: (input: MeasurementLogInput) => Promise<void>;
  readOnly?: boolean;
}

function todayLocalISO(): string {
  const now = new Date();
  const offset = now.getTimezoneOffset() * 60_000;
  return new Date(now.getTime() - offset).toISOString().slice(0, 10);
}

function currentLocalTime(): string {
  const now = new Date();
  return `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
}

function isRecord(value: unknown): value is Record<string, number> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function DailyLogger({ onSubmit, readOnly = false }: DailyLoggerProps) {
  const { t } = useTranslation();
  const [date, setDate] = useState(todayLocalISO());
  const [time, setTime] = useState(currentLocalTime());
  const [values, setValues] = useState<FormValues>({});
  const [note, setNote] = useState("");
  const [isSaving, setIsSaving] = useState(false);
  const [activeCategory, setActiveCategory] = useState<string>("all");
  const [status, setStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  const visibleVariables = useMemo(() => {
    const loggable = CLINICAL_VARIABLES.filter((variable) => !variable.constant);
    if (activeCategory === "all") return loggable;
    return loggable.filter((variable) => variable.category === activeCategory);
  }, [activeCategory]);

  const setSimpleValue = (variableId: string, raw: string) => {
    const parsed = Number(raw);
    setValues((prev) => ({
      ...prev,
      [variableId]: raw === "" || Number.isNaN(parsed) ? undefined : parsed,
    }));
  };

  const setCompositeValue = (
    variableId: string,
    subKey: string,
    raw: string,
  ) => {
    const parsed = Number(raw);
    setValues((prev) => {
      const current = isRecord(prev[variableId])
        ? { ...(prev[variableId] as Record<string, number>) }
        : {};
      if (raw === "" || Number.isNaN(parsed)) {
        delete current[subKey];
      } else {
        current[subKey] = parsed;
      }
      return {
        ...prev,
        [variableId]: Object.keys(current).length > 0 ? current : undefined,
      };
    });
  };

  const handleSubmit = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    setStatus(null);
    setIsSaving(true);
    try {
      const entries: MeasurementEntryInput[] = [];
      for (const [variableId, rawValue] of Object.entries(values)) {
        const variable = CLINICAL_VARIABLES.find((v) => v.id === variableId);
        if (!variable) continue;

        let entryValues: Record<string, number>;
        if (isRecord(rawValue)) {
          entryValues = rawValue;
        } else if (typeof rawValue === "number") {
          entryValues = { value: rawValue };
        } else {
          continue;
        }
        if (Object.keys(entryValues).length === 0) continue;

        entries.push({
          variableId,
          values: entryValues,
          snapshot: buildMeasurementSnapshot(variable, t),
        });
      }

      if (entries.length === 0) {
        setStatus({ kind: "error", text: t("measurements.errorEmpty") });
        return;
      }

      const measuredAt = new Date(`${date}T${time}`).toISOString();
      await onSubmit({
        measuredAt,
        note: note.trim() || undefined,
        entries,
      });
      setValues({});
      setNote("");
      setStatus({ kind: "success", text: t("measurements.success") });
    } catch {
      setStatus({ kind: "error", text: t("measurements.error") });
    } finally {
      setIsSaving(false);
    }
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="space-y-6 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
    >
      <div className="space-y-3 border-b border-(--color-border) pb-4">
        <h2 className="text-lg font-semibold">{t("measurements.title")}</h2>
        {readOnly && (
          <p className="rounded-lg bg-(--color-surface-muted) p-2 text-xs text-(--color-muted)">
            {t("measurements.readOnly")}
          </p>
        )}
        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
            {t("measurements.date")}
            <input
              type="date"
              value={date}
              required
              onChange={(e) => setDate(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
            />
          </label>
          <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
            {t("measurements.time")}
            <input
              type="time"
              value={time}
              required
              onChange={(e) => setTime(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
            />
          </label>
        </div>
      </div>

      <div className="flex flex-wrap gap-2 pb-1">
        <button
          type="button"
          onClick={() => setActiveCategory("all")}
          className={`shrink-0 rounded-full px-3 py-1.5 text-sm ${
            activeCategory === "all"
              ? "bg-(--color-primary) text-(--color-primary-foreground)"
              : "bg-(--color-surface-muted) text-(--color-soft-text)"
          }`}
        >
          {t("measurements.all")}
        </button>
        {Object.values(CATEGORIES).map((category) => (
          <button
            key={category.id}
            type="button"
            onClick={() => setActiveCategory(category.id)}
            className={`shrink-0 rounded-full px-3 py-1.5 text-sm ${
              activeCategory === category.id
                ? "bg-(--color-primary) text-(--color-primary-foreground)"
                : "bg-(--color-surface-muted) text-(--color-soft-text)"
            }`}
          >
            <span aria-hidden="true">{category.emoji}</span>{" "}
            {t(category.labelKey)}
          </button>
        ))}
      </div>

      <div className="grid grid-cols-1 gap-5">
        {visibleVariables.map((variable) => {
          const Icon = variable.icon;
          return (
            <div key={variable.id} className="space-y-2">
              <div className="flex items-center gap-2 text-sm font-medium">
                <Icon className="size-4 text-(--color-icon)" aria-hidden="true" />
                {t(variable.labelKey)}
              </div>

              {variable.inputType === "number" && (
                <div className="relative">
                  <input
                    type="number"
                    inputMode="decimal"
                    step={variable.validation?.step ?? 1}
                    min={variable.validation?.min}
                    max={variable.validation?.max}
                    value={
                      typeof values[variable.id] === "number"
                        ? String(values[variable.id])
                        : ""
                    }
                    aria-label={t(variable.labelKey)}
                    onChange={(e) => setSimpleValue(variable.id, e.target.value)}
                    className="w-full rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 pr-16"
                  />
                  {variable.unit && (
                    <span className="absolute right-3 top-1/2 -translate-y-1/2 text-xs text-(--color-muted)">
                      {variable.unit}
                    </span>
                  )}
                </div>
              )}

              {variable.inputType === "range" && (
                <div className="space-y-2">
                  <input
                    type="range"
                    min={variable.validation?.min ?? 0}
                    max={variable.validation?.max ?? 10}
                    step={variable.validation?.step ?? 1}
                    value={
                      typeof values[variable.id] === "number"
                        ? (values[variable.id] as number)
                        : (variable.validation?.min ?? 0)
                    }
                    aria-label={t(variable.labelKey)}
                    onChange={(e) => setSimpleValue(variable.id, e.target.value)}
                    className="w-full accent-(--color-primary)"
                  />
                  <div className="text-right text-sm font-semibold">
                    {typeof values[variable.id] === "number"
                      ? String(values[variable.id])
                      : (variable.validation?.min ?? 0)}
                    {variable.unit ? ` ${variable.unit}` : ""}
                  </div>
                </div>
              )}

              {variable.inputType === "composite" && variable.subFields && (
                <div className="grid grid-cols-2 gap-2 rounded-xl border border-(--color-border) p-3">
                  {variable.subFields.map((sub) => {
                    const current = isRecord(values[variable.id])
                      ? (values[variable.id] as Record<string, number>)
                      : {};
                    return (
                      <label key={sub.key} className="space-y-1">
                        <input
                          type="number"
                          inputMode="decimal"
                          min={sub.validation?.min}
                          max={sub.validation?.max}
                          value={
                            current[sub.key] !== undefined
                              ? String(current[sub.key])
                              : ""
                          }
                          onChange={(e) =>
                            setCompositeValue(
                              variable.id,
                              sub.key,
                              e.target.value,
                            )
                          }
                          className="w-full rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm"
                        />
                        <span className="flex items-center justify-between text-[11px] text-(--color-muted)">
                          <span>{t(sub.labelKey)}</span>
                          <span>{sub.unit}</span>
                        </span>
                      </label>
                    );
                  })}
                </div>
              )}
            </div>
          );
        })}
      </div>

      <div className="space-y-3 border-t border-(--color-border) pt-4">
        <label className="flex flex-col gap-1 text-sm font-medium">
          {t("measurements.notes")}
          <textarea
            rows={2}
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder={t("measurements.notesPlaceholder")}
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm font-normal"
          />
        </label>

        {status && (
          <p
            role="status"
            className={`text-sm ${
              status.kind === "error" ? "text-(--color-danger)" : "text-(--color-success)"
            }`}
          >
            {status.text}
          </p>
        )}

        <button
          type="submit"
          disabled={isSaving || readOnly}
          className="flex w-full items-center justify-center gap-2 rounded-xl bg-(--color-primary) py-3 font-medium text-(--color-primary-foreground) disabled:opacity-50"
        >
          <Plus className="size-4" aria-hidden="true" />
          {isSaving ? t("measurements.saving") : t("measurements.save")}
        </button>
      </div>
    </form>
  );
}
