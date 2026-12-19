import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Activity, ChevronLeft, ChevronRight } from "lucide-react";
import { CLINICAL_VARIABLES, getVariableById } from "@/config/variables";
import { commandErrorMessage, listMeasurements } from "@/lib/commands";
import { formatLocalTime, monthRange, toLocalDateISO } from "@/lib/date";
import type { MeasurementDto } from "@/types";

function formatValue(value: number): string {
  return Number.isInteger(value) ? String(value) : String(Number(value.toFixed(2)));
}

function formatMeasurement(measurement: MeasurementDto): string {
  if (measurement.subFields.length > 0) {
    const parts = measurement.subFields
      .map((sub) => measurement.values[sub.key])
      .filter((value): value is number => value !== undefined)
      .map(formatValue);
    const unit = measurement.subFields[0]?.unit ?? measurement.unit;
    return `${parts.join("/")}${unit ? ` ${unit}` : ""}`;
  }
  const value = measurement.values.value;
  if (value === undefined) return "";
  const unit = measurement.unit;
  if (!unit) return formatValue(value);
  if (unit.startsWith("/")) return `${formatValue(value)}${unit}`;
  return `${formatValue(value)} ${unit}`;
}

interface DayGroup {
  dateKey: string;
  entries: MeasurementDto[];
}

export function MeasurementHistory() {
  const { t, i18n } = useTranslation();
  const [cursor, setCursor] = useState(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), 1);
  });
  const [variableFilter, setVariableFilter] = useState("all");
  const [measurements, setMeasurements] = useState<MeasurementDto[]>([]);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setError(null);
      const { from, to } = monthRange(cursor);
      setMeasurements(
        await listMeasurements(
          from,
          to,
          variableFilter === "all" ? undefined : variableFilter,
        ),
      );
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  }, [cursor, variableFilter]);

  useEffect(() => {
    void load();
  }, [load]);

  const groups = useMemo<DayGroup[]>(() => {
    const byDay = new Map<string, MeasurementDto[]>();
    for (const measurement of measurements) {
      const key = toLocalDateISO(new Date(measurement.measuredAt));
      const list = byDay.get(key) ?? [];
      list.push(measurement);
      byDay.set(key, list);
    }
    return [...byDay.entries()]
      .sort(([a], [b]) => (a < b ? 1 : -1))
      .map(([dateKey, entries]) => ({
        dateKey,
        entries: entries.sort(
          (a, b) =>
            new Date(b.measuredAt).getTime() - new Date(a.measuredAt).getTime(),
        ),
      }));
  }, [measurements]);

  const monthLabel = cursor.toLocaleDateString(i18n.language, {
    month: "long",
    year: "numeric",
  });

  return (
    <section className="space-y-4">
      <div className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <div className="flex items-center justify-between gap-2">
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <Activity className="size-5" aria-hidden="true" />
            {t("vitals.title")}
          </h2>
          <div className="flex items-center gap-1">
            <button
              type="button"
              aria-label={t("vitals.prev")}
              onClick={() =>
                setCursor(
                  new Date(cursor.getFullYear(), cursor.getMonth() - 1, 1),
                )
              }
              className="rounded-lg p-1.5 hover:bg-(--color-surface-muted)"
            >
              <ChevronLeft className="size-4" aria-hidden="true" />
            </button>
            <span className="min-w-32 text-center text-sm font-medium capitalize">
              {monthLabel}
            </span>
            <button
              type="button"
              aria-label={t("vitals.next")}
              onClick={() =>
                setCursor(
                  new Date(cursor.getFullYear(), cursor.getMonth() + 1, 1),
                )
              }
              className="rounded-lg p-1.5 hover:bg-(--color-surface-muted)"
            >
              <ChevronRight className="size-4" aria-hidden="true" />
            </button>
          </div>
        </div>

        <label className="mt-3 flex flex-col gap-1 text-xs text-(--color-muted)">
          {t("vitals.filter")}
          <select
            value={variableFilter}
            onChange={(e) => setVariableFilter(e.target.value)}
            className="rounded-lg border border-(--color-border) bg-transparent px-2 py-2 text-sm text-(--color-text)"
          >
            <option value="all">{t("vitals.all")}</option>
            {CLINICAL_VARIABLES.map((variable) => (
              <option key={variable.id} value={variable.id}>
                {t(variable.labelKey)}
              </option>
            ))}
          </select>
        </label>

        <p className="mt-2 text-xs text-(--color-muted)">
          {t("vitals.count", { count: measurements.length })}
        </p>

        {error && (
          <p role="alert" className="mt-2 text-sm text-(--color-danger)">
            {error}
          </p>
        )}
      </div>

      {groups.length === 0 ? (
        <p className="rounded-2xl border border-dashed border-(--color-border) p-6 text-center text-sm text-(--color-muted)">
          {t("vitals.empty")}
        </p>
      ) : (
        <div className="space-y-4 lg:grid lg:grid-cols-2 lg:items-start lg:gap-4 lg:space-y-0">
          {groups.map((group) => (
          <div key={group.dateKey} className="space-y-2">
            <h3 className="text-xs font-medium uppercase tracking-wide text-(--color-muted)">
              {new Date(`${group.dateKey}T00:00:00`).toLocaleDateString(
                i18n.language,
                { weekday: "short", day: "2-digit", month: "short" },
              )}
            </h3>
            <ul className="space-y-2">
              {group.entries.map((measurement) => {
                const definition = getVariableById(measurement.variableId);
                const Icon = definition?.icon ?? Activity;
                return (
                  <li
                    key={measurement.eventId}
                    className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-3"
                  >
                    <div className="flex items-start justify-between gap-3">
                      <div className="flex min-w-0 items-center gap-2">
                        <Icon
                          className="size-4 shrink-0 text-(--color-icon)"
                          aria-hidden="true"
                        />
                        <div className="min-w-0">
                          <p className="truncate text-sm font-medium">
                            {measurement.labelKey
                              ? t(measurement.labelKey, {
                                  defaultValue: measurement.label,
                                })
                              : measurement.label}
                          </p>
                          <p className="text-xs text-(--color-muted)">
                            {formatLocalTime(measurement.measuredAt)}
                          </p>
                        </div>
                      </div>
                      <span className="shrink-0 text-sm font-semibold">
                        {formatMeasurement(measurement)}
                      </span>
                    </div>
                    {measurement.note && (
                      <p className="mt-2 rounded-lg bg-(--color-surface-subtle) px-2 py-1.5 text-xs text-(--color-muted)">
                        <span className="font-medium">{t("vitals.note")}: </span>
                        {measurement.note}
                      </p>
                    )}
                  </li>
                );
              })}
            </ul>
          </div>
          ))}
        </div>
      )}
    </section>
  );
}
