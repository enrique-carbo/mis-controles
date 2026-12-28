import { useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { Plus, Trash2, X } from "lucide-react";
import { todayLocalISO } from "@/lib/date";
import type {
  MedicationDto,
  MedicationInput,
  MedicationSchedule,
  ScheduledDoseInput,
} from "@/types";

const COLOR_OPTIONS = [
  { nameKey: "colors.red", value: "#ef4444" },
  { nameKey: "colors.blue", value: "#3b82f6" },
  { nameKey: "colors.green", value: "#22c55e" },
  { nameKey: "colors.orange", value: "#f97316" },
  { nameKey: "colors.purple", value: "#a855f7" },
  { nameKey: "colors.pink", value: "#ec4899" },
  { nameKey: "colors.cyan", value: "#06b6d4" },
  { nameKey: "colors.amber", value: "#f59e0b" },
];

const WEEKDAY_KEYS = [
  "weekdays.mon",
  "weekdays.tue",
  "weekdays.wed",
  "weekdays.thu",
  "weekdays.fri",
  "weekdays.sat",
  "weekdays.sun",
];

type ScheduleMode = "daily" | "weekly" | "every_n_days" | "single";

interface WeeklyDayDraft {
  time: string;
  dose: string;
}

interface MedicationFormProps {
  medication: MedicationDto | null;
  isSaving: boolean;
  onSubmit: (input: MedicationInput) => void;
  onCancel: () => void;
  onDelete?: () => void;
}

function initialTimes(doses: ScheduledDoseInput[] | undefined): string[] {
  return doses && doses.length > 0
    ? doses.map((item) => item.time)
    : ["09:00"];
}

export function MedicationForm({
  medication,
  isSaving,
  onSubmit,
  onCancel,
  onDelete,
}: MedicationFormProps) {
  const { t } = useTranslation();
  const editingId = medication?.id ?? null;

  const [name, setName] = useState(medication?.name ?? "");
  const [dosage, setDosage] = useState(medication?.dosage ?? "");
  const [mode, setMode] = useState<ScheduleMode>(() => {
    if (medication?.schedule.kind === "weekly") return "weekly";
    if (medication?.schedule.kind === "every_n_days") return "every_n_days";
    if (medication?.schedule.kind === "single") return "single";
    return "daily";
  });
  const [times, setTimes] = useState<string[]>(() => {
    const schedule = medication?.schedule;
    if (schedule?.kind === "single") return [schedule.time];
    if (schedule?.kind === "daily" || schedule?.kind === "every_n_days") {
      return initialTimes(schedule.times);
    }
    return ["09:00"];
  });
  const [everyDays, setEveryDays] = useState(() => {
    const schedule = medication?.schedule;
    return schedule?.kind === "every_n_days"
      ? String(schedule.everyDays)
      : "2";
  });
  const [weeklyDays, setWeeklyDays] = useState<
    Record<number, WeeklyDayDraft>
  >(() => {
    const schedule = medication?.schedule;
    if (schedule?.kind !== "weekly") return {};
    return Object.fromEntries(
      Object.entries(schedule.days).map(([weekday, doses]) => [
        Number(weekday),
        {
          time: doses[0]?.time ?? "09:00",
          dose: doses[0]?.dose ?? "",
        },
      ]),
    );
  });
  const [startDate, setStartDate] = useState(
    medication?.startDate ?? todayLocalISO(),
  );
  const [isTemporary, setIsTemporary] = useState(
    medication?.isTemporary ?? false,
  );
  const [endDate, setEndDate] = useState(medication?.endDate ?? "");
  const isSingleDose = mode === "single";
  const effectiveTemporary = isSingleDose ? true : isTemporary;
  const effectiveEndDate = isSingleDose ? startDate : endDate;
  const [color, setColor] = useState(
    medication?.color ?? COLOR_OPTIONS[1].value,
  );

  const changeMode = (next: ScheduleMode) => {
    if (next === "single") {
      setIsTemporary(true);
      setEndDate(startDate);
    } else if (mode === "single") {
      setIsTemporary(false);
      setEndDate("");
    }
    setMode(next);
  };

  const updateTime = (index: number, value: string) => {
    setTimes((prev) => prev.map((time, i) => (i === index ? value : time)));
  };

  const toggleWeekday = (weekday: number) => {
    setWeeklyDays((prev) => {
      if (prev[weekday]) {
        const { [weekday]: _removed, ...rest } = prev;
        return rest;
      }
      return {
        ...prev,
        [weekday]: {
          time: times[0] || "09:00",
          dose: "",
        },
      };
    });
  };

  const updateWeeklyDay = (
    weekday: number,
    patch: Partial<WeeklyDayDraft>,
  ) => {
    setWeeklyDays((prev) => {
      const current = prev[weekday];
      if (!current) return prev;
      return { ...prev, [weekday]: { ...current, ...patch } };
    });
  };

  const buildSchedule = (): MedicationSchedule => {
    const simpleTimes = (): ScheduledDoseInput[] =>
      times
        .filter((time) => Boolean(time))
        .map((time) => ({ time, dose: null }));

    if (mode === "weekly") {
      const days: Record<string, ScheduledDoseInput[]> = {};
      for (const weekday of Object.keys(weeklyDays).sort(
        (a, b) => Number(a) - Number(b),
      )) {
        const draft = weeklyDays[Number(weekday)];
        days[weekday] = [
          {
            time: draft.time || "09:00",
            dose: draft.dose.trim() ? draft.dose.trim() : null,
          },
        ];
      }
      return { kind: "weekly", days };
    }
    if (mode === "single") {
      return { kind: "single", time: times[0] || "09:00" };
    }
    if (mode === "every_n_days") {
      return {
        kind: "every_n_days",
        everyDays: Math.max(1, Number(everyDays) || 1),
        times: simpleTimes(),
      };
    }
    return { kind: "daily", times: simpleTimes() };
  };

  const handleSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    onSubmit({
      id: editingId ?? undefined,
      name: name.trim(),
      dosage: dosage.trim() || undefined,
      schedule: buildSchedule(),
      startDate,
      endDate:
        effectiveTemporary && effectiveEndDate
          ? effectiveEndDate
          : undefined,
      color,
      isTemporary: effectiveTemporary,
    });
  };

  const selectedWeekdays = Object.keys(weeklyDays)
    .map(Number)
    .sort((a, b) => a - b);

  return (
    <form
      onSubmit={handleSubmit}
      className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
    >
      <div className="flex items-center justify-between">
        <h3 className="font-medium">
          {editingId ? t("meds.edit") : t("meds.add")}
        </h3>
        <button
          type="button"
          onClick={onCancel}
          aria-label={t("meds.cancel")}
          className="rounded-full p-1 text-(--color-subtle-text) hover:bg-(--color-surface-muted)"
        >
          <X className="size-5" aria-hidden="true" />
        </button>
      </div>

      {editingId && (
        <p className="rounded-lg bg-(--color-surface-muted) p-2 text-xs text-(--color-muted)">
          {t("meds.editVersionHint")}
        </p>
      )}

      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("meds.name")}
        <input
          required
          value={name}
          onChange={(e) => setName(e.target.value)}
          placeholder={t("meds.namePlaceholder")}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
        />
      </label>

      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("meds.dosage")}
        <input
          value={dosage}
          onChange={(e) => setDosage(e.target.value)}
          placeholder={t("meds.dosagePlaceholder")}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
        />
      </label>

      <div className="space-y-2">
        <span className="text-sm font-medium">{t("meds.frequency")}</span>
        <div className="flex flex-wrap gap-2">
          {(
            [
              ["daily", "meds.modeDaily"],
              ["weekly", "meds.modeWeekly"],
              ["every_n_days", "meds.modeEveryNDays"],
              ["single", "meds.modeSingle"],
            ] as const
          ).map(([value, labelKey]) => (
            <button
              key={value}
              type="button"
              onClick={() => changeMode(value)}
              className={`rounded-full px-3 py-1.5 text-sm ${
                mode === value
                  ? "bg-(--color-primary) text-(--color-primary-foreground)"
                  : "bg-(--color-surface-muted) text-(--color-soft-text)"
              }`}
            >
              {t(labelKey)}
            </button>
          ))}
        </div>
      </div>

      {mode === "weekly" ? (
        <div className="space-y-3">
          <span className="text-sm font-medium">{t("meds.weekdays")}</span>
          <div className="flex flex-wrap gap-1.5">
            {WEEKDAY_KEYS.map((labelKey, weekday) => {
              const selected = Boolean(weeklyDays[weekday]);
              return (
                <button
                  key={weekday}
                  type="button"
                  onClick={() => toggleWeekday(weekday)}
                  aria-pressed={selected}
                  className={`rounded-full px-3 py-1.5 text-xs font-medium ${
                    selected
                      ? "bg-(--color-primary) text-(--color-primary-foreground)"
                      : "bg-(--color-surface-muted) text-(--color-soft-text)"
                  }`}
                >
                  {t(labelKey)}
                </button>
              );
            })}
          </div>

          {selectedWeekdays.map((weekday) => (
            <div
              key={weekday}
              className="flex items-end gap-2 rounded-xl border border-(--color-border) p-2"
            >
              <span className="w-9 pb-2.5 text-xs font-medium">
                {t(WEEKDAY_KEYS[weekday])}
              </span>
              <label className="flex flex-1 flex-col gap-1 text-[11px] text-(--color-muted)">
                {t("meds.time")}
                <input
                  type="time"
                  value={weeklyDays[weekday].time}
                  onChange={(e) =>
                    updateWeeklyDay(weekday, { time: e.target.value })
                  }
                  className="rounded-lg border border-(--color-border) bg-transparent px-2 py-1.5 text-sm text-(--color-text)"
                />
              </label>
              <label className="flex flex-1 flex-col gap-1 text-[11px] text-(--color-muted)">
                {t("meds.doseOverride")}
                <input
                  value={weeklyDays[weekday].dose}
                  onChange={(e) =>
                    updateWeeklyDay(weekday, { dose: e.target.value })
                  }
                  placeholder={dosage || t("meds.doseOverridePlaceholder")}
                  className="w-full rounded-lg border border-(--color-border) bg-transparent px-2 py-1.5 text-sm text-(--color-text)"
                />
              </label>
              <button
                type="button"
                onClick={() => toggleWeekday(weekday)}
                aria-label={t("meds.removeDay")}
                className="rounded-lg p-2 text-(--color-subtle-text) hover:bg-(--color-surface-muted) hover:text-(--color-danger)"
              >
                <Trash2 className="size-4" aria-hidden="true" />
              </button>
            </div>
          ))}
        </div>
      ) : isSingleDose ? (
        <label className="flex flex-col gap-1 text-sm font-medium">
          {t("meds.time")}
          <input
            type="time"
            required
            value={times[0] ?? "09:00"}
            onChange={(e) => setTimes([e.target.value])}
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
          />
        </label>
      ) : (
        <div className="space-y-2">
          {mode === "every_n_days" && (
            <label className="flex items-center gap-2 text-sm font-medium">
              {t("meds.everyPrefix")}
              <input
                type="number"
                min={1}
                max={365}
                required
                value={everyDays}
                onChange={(e) => setEveryDays(e.target.value)}
                className="w-20 rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm font-normal"
              />
              {t("meds.everySuffix")}
            </label>
          )}
          <span className="text-sm font-medium">{t("meds.times")}</span>
          {times.map((time, index) => (
            <div key={index} className="flex items-center gap-2">
              <input
                type="time"
                required
                value={time}
                onChange={(e) => updateTime(index, e.target.value)}
                className="flex-1 rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm"
              />
              {times.length > 1 && (
                <button
                  type="button"
                  onClick={() =>
                    setTimes((prev) => prev.filter((_, i) => i !== index))
                  }
                  className="rounded-lg p-2 text-(--color-subtle-text) hover:bg-(--color-surface-muted) hover:text-(--color-danger)"
                  aria-label={t("meds.removeTime")}
                >
                  <Trash2 className="size-4" aria-hidden="true" />
                </button>
              )}
            </div>
          ))}
          <button
            type="button"
            onClick={() => setTimes((prev) => [...prev, "20:00"])}
            className="flex items-center gap-1 text-sm text-(--color-soft-text)"
          >
            <Plus className="size-4" aria-hidden="true" />
            {t("meds.addTime")}
          </button>
        </div>
      )}

      <div className="grid grid-cols-2 gap-3">
        <label className="flex flex-col gap-1 text-sm font-medium">
          {t("meds.startDate")}
          <input
            type="date"
            required
            value={startDate}
            onChange={(e) => {
              setStartDate(e.target.value);
              if (isSingleDose) setEndDate(e.target.value);
            }}
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
          />
        </label>
        {effectiveTemporary && !isSingleDose && (
          <label className="flex flex-col gap-1 text-sm font-medium">
            {t("meds.endDate")}
            <input
              type="date"
              required
              min={startDate}
              value={endDate}
              onChange={(e) => setEndDate(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
            />
          </label>
        )}
      </div>

      {isSingleDose ? (
        <p className="rounded-lg bg-(--color-surface-muted) p-2 text-xs text-(--color-muted)">
          {t("meds.singleDoseHint")}
        </p>
      ) : (
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={isTemporary}
            onChange={(e) => {
              setIsTemporary(e.target.checked);
              if (e.target.checked && !endDate) {
                setEndDate(startDate);
              }
            }}
            className="size-4 accent-(--color-primary)"
          />
          {t("meds.temporary")}
        </label>
      )}

      <div className="space-y-2">
        <span className="text-sm font-medium">{t("meds.color")}</span>
        <div className="flex flex-wrap gap-2">
          {COLOR_OPTIONS.map((option) => (
            <button
              key={option.value}
              type="button"
              title={t(option.nameKey)}
              onClick={() => setColor(option.value)}
              aria-label={t(option.nameKey)}
              className={`size-8 rounded-full ${
                color === option.value
                  ? "ring-2 ring-(--color-primary) ring-offset-2"
                  : "opacity-70"
              }`}
              style={{ backgroundColor: option.value }}
            />
          ))}
        </div>
      </div>

      <button
        type="submit"
        disabled={isSaving}
        className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-(--color-primary-foreground) disabled:opacity-50"
      >
        {isSaving ? t("meds.saving") : t("meds.save")}
      </button>

      {medication && !medication.hasDoses && onDelete && (
        <button
          type="button"
          disabled={isSaving}
          onClick={onDelete}
          className="w-full rounded-xl border border-(--color-danger-border) py-2.5 text-sm font-medium text-(--color-danger) disabled:opacity-50"
        >
          {t("meds.delete")}
        </button>
      )}
    </form>
  );
}
