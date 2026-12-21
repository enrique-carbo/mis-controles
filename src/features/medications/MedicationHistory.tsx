import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { CalendarDays, ChevronLeft, ChevronRight, Clock, X } from "lucide-react";
import { commandErrorMessage, getDoseRange } from "@/lib/commands";
import { formatLocalTime, monthRange, toLocalDateISO } from "@/lib/date";
import type { DoseRangeDto, DoseSlotDto } from "@/types";

interface MonthDay {
  key: string;
  day: number | null;
  slots: DoseSlotDto[];
}

function buildCalendar(cursor: Date, slots: DoseSlotDto[]): MonthDay[] {
  const year = cursor.getFullYear();
  const month = cursor.getMonth();
  const first = new Date(year, month, 1);
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  const mondayOffset = (first.getDay() + 6) % 7;

  const slotsByDay = new Map<string, DoseSlotDto[]>();
  for (const slot of slots) {
    const key = toLocalDateISO(new Date(slot.scheduledAt));
    const list = slotsByDay.get(key) ?? [];
    list.push(slot);
    slotsByDay.set(key, list);
  }

  const days: MonthDay[] = [];
  for (let i = 0; i < mondayOffset; i += 1) {
    days.push({ key: `empty-start-${i}`, day: null, slots: [] });
  }
  for (let day = 1; day <= daysInMonth; day += 1) {
    const date = new Date(year, month, day);
    const key = toLocalDateISO(date);
    days.push({ key, day, slots: slotsByDay.get(key) ?? [] });
  }
  return days;
}

export function MedicationHistory() {
  const { t, i18n } = useTranslation();
  const [cursor, setCursor] = useState(() => {
    const now = new Date();
    return new Date(now.getFullYear(), now.getMonth(), 1);
  });
  const [data, setData] = useState<DoseRangeDto | null>(null);
  const [selectedDayKey, setSelectedDayKey] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setError(null);
      const { from, to } = monthRange(cursor);
      setData(await getDoseRange(from, to));
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  }, [cursor]);

  useEffect(() => {
    void load();
  }, [load]);

  const days = useMemo(
    () => (data ? buildCalendar(cursor, data.slots) : []),
    [cursor, data],
  );

  const recentDoses = useMemo(() => {
    if (!data) return [];
    return data.slots
      .filter((slot) => slot.status === "taken" || slot.status === "late")
      .sort(
        (a, b) =>
          new Date(b.scheduledAt).getTime() - new Date(a.scheduledAt).getTime(),
      )
      .slice(0, 5);
  }, [data]);

  const selectedSlots = useMemo(() => {
    if (!data || !selectedDayKey) return [];
    return data.slots
      .filter(
        (slot) =>
          toLocalDateISO(new Date(slot.scheduledAt)) === selectedDayKey,
      )
      .sort(
        (a, b) =>
          new Date(a.scheduledAt).getTime() - new Date(b.scheduledAt).getTime(),
      );
  }, [data, selectedDayKey]);

  const selectedSummary = useMemo(() => {
    const summary = {
      expected: selectedSlots.length,
      taken: 0,
      late: 0,
      omitted: 0,
      pending: 0,
      unrecorded: 0,
      adherencePercent: 0,
    };
    for (const slot of selectedSlots) {
      if (slot.status === "taken") summary.taken += 1;
      else if (slot.status === "late") summary.late += 1;
      else if (slot.status === "omitted") summary.omitted += 1;
      else if (slot.status === "pending") summary.pending += 1;
      else summary.unrecorded += 1;
    }
    summary.adherencePercent =
      summary.expected === 0
        ? 0
        : Math.trunc(((summary.taken + summary.late) * 100) / summary.expected);
    return summary;
  }, [selectedSlots]);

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

  const statusDot = (slot: DoseSlotDto) =>
    slot.status === "taken"
      ? "bg-(--color-success-dot)"
      : slot.status === "late"
        ? "bg-(--color-warning-dot)"
        : slot.status === "omitted"
          ? "bg-slate-400"
          : slot.status === "unrecorded"
            ? "bg-(--color-danger)"
            : "bg-slate-200";

  return (
    <section className="space-y-4 lg:grid lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)] lg:items-start lg:gap-4 lg:space-y-0">
      <div className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <CalendarDays className="size-5" aria-hidden="true" />
            {t("history.title")}
          </h2>
          <div className="flex items-center gap-1">
            <button
              type="button"
              aria-label={t("history.prev")}
              onClick={() => {
                setSelectedDayKey(null);
                setCursor(
                  new Date(cursor.getFullYear(), cursor.getMonth() - 1, 1),
                );
              }}
              className="rounded-lg p-1.5 hover:bg-(--color-surface-muted)"
            >
              <ChevronLeft className="size-4" aria-hidden="true" />
            </button>
            <span className="min-w-32 text-center text-sm font-medium capitalize">
              {monthLabel}
            </span>
            <button
              type="button"
              aria-label={t("history.next")}
              onClick={() => {
                setSelectedDayKey(null);
                setCursor(
                  new Date(cursor.getFullYear(), cursor.getMonth() + 1, 1),
                );
              }}
              className="rounded-lg p-1.5 hover:bg-(--color-surface-muted)"
            >
              <ChevronRight className="size-4" aria-hidden="true" />
            </button>
          </div>
        </div>

        {data && (
          <div className="mt-3 flex flex-wrap gap-x-4 gap-y-1 text-xs text-(--color-muted)">
            <span>
              {t("history.adherence", {
                percent: data.summary.adherencePercent,
              })}
            </span>
            <span>{t("history.total", { count: data.summary.expected })}</span>
          </div>
        )}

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
                aria-pressed={selectedDayKey === day.key}
                onClick={() =>
                  setSelectedDayKey((current) =>
                    current === day.key ? null : day.key,
                  )
                }
                className={`aspect-square rounded-lg border p-1 text-left ${
                  day.slots.some((slot) => slot.status === "unrecorded")
                    ? "border-(--color-danger-border) bg-(--color-danger-soft)"
                    : day.slots.some((slot) => slot.status === "omitted")
                      ? "border-(--color-border-strong) bg-(--color-surface-muted)"
                      : day.slots.some(
                            (slot) =>
                              slot.status === "taken" ||
                              slot.status === "late",
                          )
                        ? "border-(--color-success-border) bg-(--color-success-soft)"
                        : "border-(--color-border) bg-transparent"
                } ${
                  selectedDayKey === day.key
                    ? "ring-2 ring-(--color-primary) ring-offset-1 ring-offset-(--color-surface)"
                    : ""
                }`}
              >
                <span className="text-[11px] font-medium">{day.day}</span>
                <div className="mt-0.5 flex flex-wrap gap-0.5">
                  {day.slots.slice(0, 4).map((slot, index) => (
                    <span
                      key={index}
                      className={`size-1.5 rounded-full ${statusDot(slot)}`}
                    />
                  ))}
                </div>
              </button>
            ),
          )}
        </div>
      </div>

      {selectedDayKey ? (
        <div className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
          <div className="flex items-start justify-between gap-2">
            <div>
              <p className="text-[11px] uppercase tracking-wide text-(--color-muted)">
                {t("history.dayDetail")}
              </p>
              <h3 className="text-sm font-medium capitalize">
                {selectedDayLabel}
              </h3>
            </div>
            <button
              type="button"
              onClick={() => setSelectedDayKey(null)}
              aria-label={t("history.closeDay")}
              className="rounded-full p-1 text-(--color-muted) hover:bg-(--color-surface-muted)"
            >
              <X className="size-4" aria-hidden="true" />
            </button>
          </div>

          {selectedSlots.length === 0 ? (
            <p className="mt-3 text-xs text-(--color-muted)">
              {t("doses.empty")}
            </p>
          ) : (
            <>
              <div className="mt-3 space-y-1 text-xs text-(--color-muted)">
                <p className="font-medium text-(--color-text)">
                  {t("history.adherence", {
                    percent: selectedSummary.adherencePercent,
                  })}
                </p>
                <p>
                  {t("doses.summaryCount", {
                    taken: selectedSummary.taken,
                    late: selectedSummary.late,
                    omitted: selectedSummary.omitted,
                    unrecorded: selectedSummary.unrecorded,
                    pending: selectedSummary.pending,
                  })}
                </p>
              </div>
              <ul className="mt-3 space-y-2">
                {selectedSlots.map((slot) => (
                  <li
                    key={`${slot.medicationId}-${slot.scheduledAt}`}
                    className="flex items-center justify-between gap-2 text-xs"
                  >
                    <span className="flex min-w-0 items-center gap-2 font-medium">
                      <span
                        className={`size-2 shrink-0 rounded-full ${statusDot(slot)}`}
                      />
                      <span className="truncate">
                        {slot.medicationName}
                        {slot.expectedDose ? ` · ${slot.expectedDose}` : ""}
                      </span>
                    </span>
                    <span className="flex shrink-0 items-center gap-1 text-(--color-muted)">
                      <Clock className="size-3" aria-hidden="true" />
                      {formatLocalTime(slot.scheduledAt)} ·{" "}
                      {slot.status === "pending" && slot.overdue
                        ? t("doses.overdue")
                        : t(`doses.status.${slot.status}`)}
                    </span>
                  </li>
                ))}
              </ul>
            </>
          )}
        </div>
      ) : (
        <div className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
          <h3 className="text-sm font-medium">{t("history.lastDoses")}</h3>
          {recentDoses.length === 0 ? (
            <p className="mt-2 text-xs text-(--color-muted)">
              {t("history.noTaken")}
            </p>
          ) : (
            <ul className="mt-2 space-y-2">
              {recentDoses.map((slot) => (
                <li
                  key={`${slot.medicationId}-${slot.scheduledAt}`}
                  className="flex items-center justify-between text-xs"
                >
                  <span className="flex items-center gap-2 font-medium">
                    <span
                      className={`size-2 rounded-full ${
                        slot.status === "late"
                          ? "bg-(--color-warning-dot)"
                          : "bg-(--color-success-dot)"
                      }`}
                    />
                    {slot.medicationName}
                    {slot.expectedDose ? ` · ${slot.expectedDose}` : ""}
                  </span>
                  <span className="flex items-center gap-1 text-(--color-muted)">
                    <Clock className="size-3" aria-hidden="true" />
                    {new Date(slot.scheduledAt).toLocaleDateString(i18n.language, {
                      day: "2-digit",
                      month: "2-digit",
                    })}{" "}
                    {formatLocalTime(slot.scheduledAt)}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </section>
  );
}
