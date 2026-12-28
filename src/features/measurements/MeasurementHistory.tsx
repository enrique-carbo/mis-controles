import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Activity,
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  X,
} from "lucide-react";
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

interface MonthDay {
  key: string;
  day: number | null;
  entries: MeasurementDto[];
}

function buildCalendar(cursor: Date, measurements: MeasurementDto[]): MonthDay[] {
  const year = cursor.getFullYear();
  const month = cursor.getMonth();
  const first = new Date(year, month, 1);
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  const mondayOffset = (first.getDay() + 6) % 7;

  const byDay = new Map<string, MeasurementDto[]>();
  for (const measurement of measurements) {
    const key = toLocalDateISO(new Date(measurement.measuredAt));
    const list = byDay.get(key) ?? [];
    list.push(measurement);
    byDay.set(key, list);
  }

  const days: MonthDay[] = [];
  for (let i = 0; i < mondayOffset; i += 1) {
    days.push({ key: `empty-start-${i}`, day: null, entries: [] });
  }
  for (let day = 1; day <= daysInMonth; day += 1) {
    const date = new Date(year, month, day);
    const key = toLocalDateISO(date);
    days.push({ key, day, entries: byDay.get(key) ?? [] });
  }
  return days;
}

function byNewestFirst(a: MeasurementDto, b: MeasurementDto): number {
  return new Date(b.measuredAt).getTime() - new Date(a.measuredAt).getTime();
}

function MeasurementSummary({ measurement }: { measurement: MeasurementDto }) {
  const { t } = useTranslation();
  const definition = getVariableById(measurement.variableId);
  const Icon = definition?.icon ?? Activity;

  return (
    <div className="flex items-start justify-between gap-3">
      <div className="flex min-w-0 items-center gap-2">
        <Icon className="size-4 shrink-0 text-(--color-icon)" aria-hidden="true" />
        <div className="min-w-0">
          <p className="truncate text-sm font-medium">
            {measurement.labelKey
              ? t(measurement.labelKey, { defaultValue: measurement.label })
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
  );
}

export function MeasurementHistory() {
  const { t, i18n } = useTranslation();
  const [cursor, setCursor] = useState(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), 1);
  });
  const [variableFilter, setVariableFilter] = useState("all");
  const [measurements, setMeasurements] = useState<MeasurementDto[]>([]);
  const [selectedDayKey, setSelectedDayKey] = useState<string | null>(null);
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

  const days = useMemo(
    () => buildCalendar(cursor, measurements),
    [cursor, measurements],
  );

  const selectedDay = useMemo(
    () => days.find((day) => day.key === selectedDayKey) ?? null,
    [days, selectedDayKey],
  );

  const selectedEntries = useMemo(
    () => (selectedDay ? [...selectedDay.entries].sort(byNewestFirst) : []),
    [selectedDay],
  );

  const recent = useMemo(
    () => [...measurements].sort(byNewestFirst).slice(0, 5),
    [measurements],
  );

  const monthLabel = cursor.toLocaleDateString(i18n.language, {
    month: "long",
    year: "numeric",
  });

  const selectedDayLabel = selectedDayKey
    ? new Date(`${selectedDayKey}T00:00:00`).toLocaleDateString(i18n.language, {
        weekday: "long",
        day: "2-digit",
        month: "long",
      })
    : "";

  const changeMonth = (delta: number) => {
    setSelectedDayKey(null);
    setCursor(new Date(cursor.getFullYear(), cursor.getMonth() + delta, 1));
  };

  return (
    <section className="space-y-4 lg:grid lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)] lg:items-start lg:gap-4 lg:space-y-0">
      <div className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <div className="flex items-center justify-between gap-2">
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <CalendarDays className="size-5" aria-hidden="true" />
            {t("vitals.title")}
          </h2>
          <div className="flex items-center gap-1">
            <button
              type="button"
              aria-label={t("vitals.prev")}
              onClick={() => changeMonth(-1)}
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
              onClick={() => changeMonth(1)}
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
            onChange={(e) => {
              setSelectedDayKey(null);
              setVariableFilter(e.target.value);
            }}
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

        <div className="mt-4 grid grid-cols-7 gap-1 text-center text-[11px] font-medium text-(--color-muted)">
          {[0, 1, 2, 3, 4, 5, 6].map((index) => (
            <span key={index}>{t(`calendar.d${index}`)}</span>
          ))}
        </div>
        <div className="mt-1 grid grid-cols-7 gap-1">
          {days.map((day) =>
            day.day === null ? (
              <div key={day.key} className="aspect-square" />
            ) : (
              <button
                key={day.key}
                type="button"
                data-date={day.key}
                aria-label={`${new Date(`${day.key}T00:00:00`).toLocaleDateString(
                  i18n.language,
                  { weekday: "long", day: "numeric", month: "long" },
                )}, ${t("vitals.count", { count: day.entries.length })}`}
                aria-pressed={selectedDayKey === day.key}
                onClick={() =>
                  setSelectedDayKey((current) =>
                    current === day.key ? null : day.key,
                  )
                }
                className={`relative aspect-square rounded-lg border p-1 text-left ${
                  day.entries.length > 0
                    ? "border-(--color-primary) bg-(--color-surface-muted) font-semibold"
                    : "border-(--color-border) bg-transparent"
                } ${
                  selectedDayKey === day.key
                    ? "ring-2 ring-(--color-primary) ring-offset-1 ring-offset-(--color-surface)"
                    : ""
                }`}
              >
                <span className="text-[11px] font-medium">{day.day}</span>
                {day.entries.length > 0 && (
                  <span className="absolute right-1 bottom-1 flex items-center gap-0.5">
                    <span className="size-1.5 rounded-full bg-(--color-primary)" />
                    <span className="text-[10px] text-(--color-muted)">
                      {day.entries.length}
                    </span>
                  </span>
                )}
              </button>
            ),
          )}
        </div>
      </div>

      {selectedDayKey ? (
        <div
          role="region"
          aria-label={t("vitals.dayDetail")}
          className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
        >
          <div className="flex items-start justify-between gap-2">
            <div>
              <p className="text-[11px] uppercase tracking-wide text-(--color-muted)">
                {t("vitals.dayDetail")}
              </p>
              <h3 className="text-sm font-medium capitalize">
                {selectedDayLabel}
              </h3>
            </div>
            <button
              type="button"
              onClick={() => setSelectedDayKey(null)}
              aria-label={t("vitals.closeDay")}
              className="rounded-full p-1 text-(--color-muted) hover:bg-(--color-surface-muted)"
            >
              <X className="size-4" aria-hidden="true" />
            </button>
          </div>

          {selectedEntries.length === 0 ? (
            <p className="mt-3 text-xs text-(--color-muted)">
              {t("vitals.emptyDay")}
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {selectedEntries.map((measurement) => (
                <li
                  key={measurement.eventId}
                  className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-3"
                >
                  <MeasurementSummary measurement={measurement} />
                  {measurement.note && (
                    <p className="mt-2 rounded-lg bg-(--color-surface-subtle) px-2 py-1.5 text-xs text-(--color-muted)">
                      <span className="font-medium">{t("vitals.note")}: </span>
                      {measurement.note}
                    </p>
                  )}
                </li>
              ))}
            </ul>
          )}
        </div>
      ) : (
        <div
          role="region"
          aria-label={t("vitals.recent")}
          className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
        >
          <h3 className="text-sm font-medium">{t("vitals.recent")}</h3>
          {recent.length === 0 ? (
            <p className="mt-2 text-xs text-(--color-muted)">
              {t("vitals.empty")}
            </p>
          ) : (
            <ul className="mt-3 space-y-2">
              {recent.map((measurement) => (
                <li key={measurement.eventId} className="text-xs">
                  <p className="mb-0.5 text-(--color-muted)">
                    {new Date(measurement.measuredAt).toLocaleDateString(
                      i18n.language,
                      { day: "2-digit", month: "2-digit" },
                    )}
                  </p>
                  <MeasurementSummary measurement={measurement} />
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </section>
  );
}
