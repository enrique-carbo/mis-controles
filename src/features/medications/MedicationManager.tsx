import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  CalendarClock,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Pill,
  Plus,
  RotateCcw,
} from "lucide-react";
import {
  commandErrorMessage,
  deleteMedication,
  finishMedication,
  listMedications,
  reactivateMedication,
  saveMedication,
} from "@/lib/commands";
import { todayLocalISO } from "@/lib/date";
import type { MedicationDto, MedicationInput } from "@/types";
import { MedicationForm } from "./MedicationForm";

interface MedicationManagerProps {
  onChanged?: () => void;
  canEdit?: boolean;
}

export function MedicationManager({
  onChanged,
  canEdit = true,
}: MedicationManagerProps) {
  const { t, i18n } = useTranslation();
  const [medications, setMedications] = useState<MedicationDto[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [isFormOpen, setIsFormOpen] = useState(false);
  const [editing, setEditing] = useState<MedicationDto | null>(null);
  const [showFinished, setShowFinished] = useState(false);
  const [isSaving, setIsSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadMedications = useCallback(async () => {
    try {
      setMedications(await listMedications());
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadMedications();
  }, [loadMedications]);

  const openNew = () => {
    setError(null);
    setEditing(null);
    setIsFormOpen(true);
  };

  const openEdit = (medication: MedicationDto) => {
    setError(null);
    setEditing(medication);
    setIsFormOpen(true);
  };

  const closeForm = () => {
    setIsFormOpen(false);
    setEditing(null);
    setError(null);
  };

  const handleSubmit = async (input: MedicationInput) => {
    setError(null);
    setIsSaving(true);
    try {
      await saveMedication(input);
      await loadMedications();
      onChanged?.();
      setIsFormOpen(false);
      setEditing(null);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setIsSaving(false);
    }
  };

  const handleDelete = async (medication: MedicationDto) => {
    if (!window.confirm(t("meds.deleteConfirm"))) return;
    setError(null);
    try {
      await deleteMedication(medication.id);
      await loadMedications();
      onChanged?.();
      setIsFormOpen(false);
      setEditing(null);
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  };

  const handleFinish = async (medication: MedicationDto) => {
    if (!window.confirm(t("meds.finishConfirm"))) return;
    setError(null);
    setIsSaving(true);
    try {
      await finishMedication(medication.id);
      await loadMedications();
      onChanged?.();
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setIsSaving(false);
    }
  };

  const handleReactivate = async (medication: MedicationDto) => {
    setError(null);
    try {
      await reactivateMedication(medication.id);
      await loadMedications();
      onChanged?.();
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  };

  const today = todayLocalISO();
  const active = useMemo(
    () =>
      medications.filter(
        (medication) =>
          !medication.finishedAt &&
          (!medication.endDate || medication.endDate >= today),
      ),
    [medications, today],
  );
  const finished = useMemo(
    () =>
      medications.filter(
        (medication) =>
          Boolean(medication.finishedAt) ||
          (medication.endDate !== null && medication.endDate < today),
      ),
    [medications, today],
  );

  const formatDate = (isoDate: string) =>
    new Date(`${isoDate}T00:00:00`).toLocaleDateString(i18n.language, {
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
    });

  const formatFinishedAt = (isoDateTime: string) =>
    new Date(isoDateTime).toLocaleDateString(i18n.language, {
      day: "2-digit",
      month: "2-digit",
      year: "numeric",
    });

  return (
    <section className="space-y-4">
      <div className="flex items-center justify-between">
        <h2 className="flex items-center gap-2 text-lg font-semibold">
          <Pill className="size-5" aria-hidden="true" />
          {t("meds.title")}
        </h2>
        {!isFormOpen && canEdit && (
          <button
            type="button"
            onClick={openNew}
            className="flex items-center gap-1 rounded-xl bg-(--color-primary) px-3 py-2 text-sm font-medium text-(--color-primary-foreground)"
          >
            <Plus className="size-4" aria-hidden="true" />
            {t("meds.add")}
          </button>
        )}
      </div>

      {error && (
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}

      {isFormOpen ? (
        <MedicationForm
          key={editing?.id ?? "new"}
          medication={editing}
          isSaving={isSaving}
          onSubmit={(input) => void handleSubmit(input)}
          onCancel={closeForm}
          onDelete={
            canEdit && editing
              ? () => void handleDelete(editing)
              : undefined
          }
        />
      ) : isLoading ? (
        <p className="text-sm text-(--color-muted)">...</p>
      ) : (
        <>
          {active.length === 0 ? (
            <p className="rounded-2xl border border-dashed border-(--color-border) p-6 text-center text-sm text-(--color-muted)">
              {t("meds.emptyActive")}
            </p>
          ) : (
            <ul className="space-y-2 lg:grid lg:grid-cols-2 lg:gap-2 lg:space-y-0">
              {active.map((medication) => (
                <li
                  key={medication.id}
                  className="flex items-center justify-between gap-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-3"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <span
                      className="h-10 w-1.5 shrink-0 rounded-full"
                      style={{
                        backgroundColor: medication.color ?? "#3b82f6",
                      }}
                    />
                    <div className="min-w-0">
                      <p className="flex items-center gap-1.5 truncate font-medium">
                        {medication.name}
                        {medication.endDate && (
                          <span className="inline-flex shrink-0 items-center gap-0.5 rounded-full bg-(--color-warning-chip) px-1.5 py-0.5 text-[10px] font-medium text-(--color-warning-strong)">
                            <CalendarClock
                              className="size-3"
                              aria-hidden="true"
                            />
                            {t("meds.temporaryBadge", {
                              date: medication.endDate,
                            })}
                          </span>
                        )}
                      </p>
                      <p className="truncate text-xs text-(--color-muted)">
                        {medication.scheduleSummary}
                      </p>
                    </div>
                  </div>
                  {canEdit && (
                    <div className="flex shrink-0 flex-wrap items-center justify-end gap-1">
                      <button
                        type="button"
                        onClick={() => openEdit(medication)}
                        className="rounded-lg px-2 py-1 text-xs text-(--color-soft-text) hover:bg-(--color-surface-muted)"
                      >
                        {t("meds.edit")}
                      </button>
                      <button
                        type="button"
                        disabled={isSaving}
                        onClick={() => void handleFinish(medication)}
                        className="flex items-center gap-1 rounded-lg px-2 py-1 text-xs text-(--color-soft-text) hover:bg-(--color-surface-muted) disabled:opacity-50"
                      >
                        <CheckCircle2 className="size-3.5" aria-hidden="true" />
                        {t("meds.finish")}
                      </button>
                     </div>
                  )}
                </li>
              ))}
            </ul>
          )}

          {finished.length > 0 && (
            <div className="space-y-2">
              <button
                type="button"
                onClick={() => setShowFinished((current) => !current)}
                aria-expanded={showFinished}
                className="flex w-full items-center gap-1.5 text-sm font-medium text-(--color-soft-text)"
              >
                {showFinished ? (
                  <ChevronDown className="size-4" aria-hidden="true" />
                ) : (
                  <ChevronRight className="size-4" aria-hidden="true" />
                )}
                {t("meds.finishedTitle")} ({finished.length})
              </button>

              {showFinished && (
                <ul className="space-y-2 lg:grid lg:grid-cols-2 lg:gap-2 lg:space-y-0">
                  {finished.map((medication) => (
                    <li
                      key={medication.id}
                      className="flex items-center justify-between gap-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-3 opacity-90"
                    >
                      <div className="flex min-w-0 items-center gap-3">
                        <span
                          className="h-10 w-1.5 shrink-0 rounded-full opacity-60"
                          style={{
                            backgroundColor: medication.color ?? "#3b82f6",
                          }}
                        />
                        <div className="min-w-0">
                          <p className="flex items-center gap-1.5 truncate font-medium">
                            {medication.name}
                            <span className="inline-flex shrink-0 items-center rounded-full bg-(--color-surface-muted) px-1.5 py-0.5 text-[10px] font-medium text-(--color-muted)">
                              {t("meds.finishedBadge")}
                            </span>
                          </p>
                          <p className="truncate text-xs text-(--color-muted)">
                            {medication.scheduleSummary}
                          </p>
                          <p className="truncate text-xs text-(--color-muted)">
                            {medication.endDate
                              ? `${formatDate(medication.startDate)} – ${formatDate(medication.endDate)}`
                              : medication.finishedAt
                                ? t("meds.finishedOn", {
                                    date: formatFinishedAt(medication.finishedAt),
                                  })
                                : ""}
                          </p>
                        </div>
                      </div>
                      {canEdit && !medication.isTemporary && (
                        <button
                          type="button"
                          onClick={() => void handleReactivate(medication)}
                          className="flex shrink-0 items-center gap-1 rounded-lg px-2 py-1 text-xs text-(--color-soft-text) hover:bg-(--color-surface-muted)"
                        >
                          <RotateCcw className="size-3.5" aria-hidden="true" />
                          {t("meds.reactivate")}
                        </button>
                      )}
                    </li>
                  ))}
                </ul>
              )}
            </div>
          )}
        </>
      )}
    </section>
  );
}
