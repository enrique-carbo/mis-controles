import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Smile } from "lucide-react";
import { getVariableById } from "@/config/variables";
import {
  commandErrorMessage,
  listMeasurements,
  logMeasurements,
} from "@/lib/commands";
import { todayLocalISO } from "@/lib/date";
import { buildMeasurementSnapshot } from "./snapshot";

interface QuickMoodCardProps {
  readOnly?: boolean;
}

const MOOD_FACES: Record<number, string> = {
  1: "😞",
  2: "😕",
  3: "😐",
  4: "🙂",
  5: "😄",
};

const MOOD_VALUES = [1, 2, 3, 4, 5];

export function QuickMoodCard({ readOnly = false }: QuickMoodCardProps) {
  const { t } = useTranslation();
  const [today, setToday] = useState(todayLocalISO);
  const [checkedDate, setCheckedDate] = useState<string | null>(null);
  const [recordedDate, setRecordedDate] = useState<string | null>(null);
  const [busyValue, setBusyValue] = useState<number | null>(null);
  const [status, setStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  // La fecha local se actualiza sola para que la tarjeta vuelva al día siguiente.
  useEffect(() => {
    const timer = window.setInterval(() => setToday(todayLocalISO()), 60_000);
    return () => window.clearInterval(timer);
  }, []);

  useEffect(() => {
    let cancelled = false;
    setCheckedDate(null);
    setRecordedDate(null);
    setStatus(null);
    void (async () => {
      try {
        const existing = await listMeasurements(today, today, "mood");
        if (cancelled) return;
        setRecordedDate(existing.length > 0 ? today : null);
      } catch (err) {
        if (!cancelled) {
          setStatus({ kind: "error", text: commandErrorMessage(err) });
        }
      } finally {
        if (!cancelled) setCheckedDate(today);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [today]);

  const handleRecord = async (value: number) => {
    if (readOnly) return;
    const variable = getVariableById("mood");
    if (!variable) return;
    setBusyValue(value);
    setStatus(null);
    try {
      await logMeasurements({
        measuredAt: new Date().toISOString(),
        entries: [
          {
            variableId: variable.id,
            values: { value },
            snapshot: buildMeasurementSnapshot(variable, t),
          },
        ],
      });
      setRecordedDate(today);
      setCheckedDate(today);
    } catch (err) {
      setStatus({ kind: "error", text: commandErrorMessage(err) });
    } finally {
      setBusyValue(null);
    }
  };

  // No se muestra hasta verificar si ya hay ánimo registrado hoy.
  if (checkedDate !== today || recordedDate === today) {
    return null;
  }

  return (
    <section className="space-y-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
      <h2 className="flex items-center gap-2 text-lg font-semibold">
        <Smile className="size-5" aria-hidden="true" />
        {t("mood.title")}
      </h2>
      <p className="text-xs text-(--color-muted)">{t("mood.hint")}</p>
      {readOnly && (
        <p className="rounded-lg bg-(--color-surface-muted) p-2 text-xs text-(--color-muted)">
          {t("mood.readOnly")}
        </p>
      )}

      <div className="grid grid-cols-5 gap-2">
        {MOOD_VALUES.map((value) => (
          <button
            key={value}
            type="button"
            disabled={readOnly || busyValue !== null}
            onClick={() => void handleRecord(value)}
            aria-label={t("mood.scale", { value })}
            className="flex flex-col items-center gap-1 rounded-xl border border-(--color-border) py-2.5 text-lg transition-colors hover:bg-(--color-surface-muted) disabled:opacity-50"
          >
            <span aria-hidden="true">{MOOD_FACES[value]}</span>
            <span className="text-[11px] font-medium text-(--color-muted)">
              {busyValue === value ? "…" : value}
            </span>
          </button>
        ))}
      </div>

      {busyValue !== null && (
        <p className="text-xs text-(--color-muted)">{t("mood.saving")}</p>
      )}

      {status && (
        <p
          role="status"
          className={`text-xs ${
            status.kind === "error" ? "text-(--color-danger)" : "text-(--color-success)"
          }`}
        >
          {status.text}
        </p>
      )}
    </section>
  );
}
