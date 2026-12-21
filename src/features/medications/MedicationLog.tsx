import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CheckCircle2, Circle, CircleOff, Clock, XCircle } from "lucide-react";
import {
  commandErrorMessage,
  getDailyDoses,
  recordDoseOmitted,
  recordDoseTaken,
} from "@/lib/commands";
import { formatLocalTime, todayLocalISO } from "@/lib/date";
import type { DailyDosesDto, DoseSlotDto } from "@/types";

interface MedicationLogProps {
  refreshKey?: number;
  canRecord?: boolean;
}

function slotKey(slot: DoseSlotDto): string {
  return `${slot.medicationId}|${slot.scheduledAt}`;
}

export function MedicationLog({
  refreshKey,
  canRecord = true,
}: MedicationLogProps) {
  const { t } = useTranslation();
  const [date, setDate] = useState(todayLocalISO());
  const [doses, setDoses] = useState<DailyDosesDto | null>(null);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [omitMode, setOmitMode] = useState(false);
  const [omitReason, setOmitReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setError(null);
      setDoses(await getDailyDoses(date));
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  }, [date]);

  useEffect(() => {
    void load();
  }, [load, refreshKey]);

  const closeConfirm = () => {
    setSelectedKey(null);
    setOmitMode(false);
    setOmitReason("");
  };

  const handleTaken = async (slot: DoseSlotDto) => {
    setBusy(true);
    setError(null);
    try {
      await recordDoseTaken(slot.medicationId, slot.scheduledAt);
      closeConfirm();
      await load();
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleOmitted = async (slot: DoseSlotDto) => {
    setBusy(true);
    setError(null);
    try {
      await recordDoseOmitted(
        slot.medicationId,
        slot.scheduledAt,
        omitReason.trim() || undefined,
      );
      closeConfirm();
      await load();
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-4">
      <div className="flex items-end justify-between gap-3">
        <div>
        <h2 className="text-lg font-semibold">{t("doses.title")}</h2>
        {!canRecord && (
          <p className="text-xs text-(--color-muted)">{t("doses.readOnly")}</p>
        )}
      </div>
        <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
          {t("doses.date")}
          <input
            type="date"
            value={date}
            onChange={(e) => {
              setDate(e.target.value);
              closeConfirm();
            }}
            className="rounded-lg border border-(--color-border) bg-transparent px-2 py-1.5 text-sm text-(--color-text)"
          />
        </label>
      </div>

      {doses && (
        <div className="rounded-2xl border border-(--color-border) bg-(--color-surface) p-3">
          <div className="flex items-center justify-between text-sm font-medium">
            <span>{t("doses.summary")}</span>
            <span>{doses.summary.adherencePercent}%</span>
          </div>
          <p className="mt-1 text-xs text-(--color-muted)">
            {t("doses.summaryCount", {
              taken: doses.summary.taken,
              late: doses.summary.late,
              omitted: doses.summary.omitted,
              unrecorded: doses.summary.unrecorded,
              pending: doses.summary.pending,
            })}
          </p>
        </div>
      )}

      {error && (
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}

      {!doses ? (
        <p className="text-sm text-(--color-muted)">...</p>
      ) : doses.slots.length === 0 ? (
        <p className="rounded-2xl border border-dashed border-(--color-border) p-6 text-center text-sm text-(--color-muted)">
          {t("doses.empty")}
        </p>
      ) : (
        <ul className="space-y-2">
          {doses.slots.map((slot) => {
            const key = slotKey(slot);
            const isSelected = selectedKey === key;
            const isPending = slot.status === "pending";
            const isUnrecorded = slot.status === "unrecorded";
            const isActionable = isPending || isUnrecorded;
            return (
              <li
                key={key}
                className={`rounded-2xl border p-3 ${
                  slot.status === "taken"
                    ? "border-(--color-success-border) bg-(--color-success-soft)"
                    : slot.status === "late"
                      ? "border-(--color-warning-border) bg-(--color-warning-soft)"
                      : slot.status === "omitted"
                        ? "border-(--color-border) bg-(--color-surface-muted)"
                        : isUnrecorded
                          ? "border-(--color-danger-border) bg-(--color-danger-soft)"
                          : slot.overdue
                            ? "border-(--color-danger-border) bg-(--color-danger-soft)"
                            : "border-(--color-border) bg-(--color-surface)"
                }`}
              >
                <button
                  type="button"
                  disabled={!isActionable || !canRecord}
                  onClick={() => {
                    setSelectedKey(key);
                    setOmitMode(false);
                    setOmitReason("");
                  }}
                  className="flex w-full items-center justify-between gap-3 text-left"
                >
                  <div className="flex items-center gap-3">
                    {slot.status === "taken" ? (
                      <CheckCircle2
                        className="size-6 text-(--color-success)"
                        aria-hidden="true"
                      />
                    ) : slot.status === "late" ? (
                      <Clock className="size-6 text-(--color-warning)" aria-hidden="true" />
                    ) : slot.status === "omitted" ? (
                      <XCircle
                        className="size-6 text-(--color-subtle-text)"
                        aria-hidden="true"
                      />
                    ) : isUnrecorded ? (
                      <CircleOff
                        className="size-6 text-(--color-danger)"
                        aria-hidden="true"
                      />
                    ) : (
                      <Circle
                        className={`size-6 ${
                          slot.overdue ? "text-(--color-danger)" : "text-(--color-faint)"
                        }`}
                        aria-hidden="true"
                      />
                    )}
                    <div>
                      <p className="font-medium">{slot.medicationName}</p>
                      <p className="text-xs text-(--color-muted)">
                        {formatLocalTime(slot.scheduledAt)}
                        {slot.expectedDose ? ` · ${slot.expectedDose}` : ""}
                      </p>
                    </div>
                  </div>
                  <span className="text-xs font-medium">
                    {slot.overdue && isPending
                      ? t("doses.overdue")
                      : t(`doses.status.${slot.status}`)}
                  </span>
                </button>

                {isSelected && isActionable && canRecord && (
                  <div className="mt-3 space-y-3 border-t border-(--color-border) pt-3">
                    {!omitMode ? (
                      <>
                        <p className="text-sm">{t("doses.confirmHint")}</p>
                        <div className="flex gap-2">
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => void handleTaken(slot)}
                            className="flex-1 rounded-xl bg-green-600 py-2.5 text-sm font-medium text-white disabled:opacity-50"
                          >
                            {busy ? t("doses.saving") : t("doses.confirmTaken")}
                          </button>
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => setOmitMode(true)}
                            className="rounded-xl border border-(--color-border) px-3 py-2.5 text-sm"
                          >
                            {t("doses.omit")}
                          </button>
                          <button
                            type="button"
                            onClick={closeConfirm}
                            className="rounded-xl px-3 py-2.5 text-sm text-(--color-muted)"
                          >
                            {t("doses.cancel")}
                          </button>
                        </div>
                      </>
                    ) : (
                      <>
                        <label className="flex flex-col gap-1 text-sm">
                          {t("doses.omitReason")}
                          <input
                            value={omitReason}
                            onChange={(e) => setOmitReason(e.target.value)}
                            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm"
                          />
                        </label>
                        <div className="flex gap-2">
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => void handleOmitted(slot)}
                            className="flex-1 rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
                          >
                            {busy
                              ? t("doses.saving")
                              : t("doses.confirmOmit")}
                          </button>
                          <button
                            type="button"
                            onClick={() => setOmitMode(false)}
                            className="rounded-xl px-3 py-2.5 text-sm text-(--color-muted)"
                          >
                            {t("doses.cancel")}
                          </button>
                        </div>
                      </>
                    )}
                  </div>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
