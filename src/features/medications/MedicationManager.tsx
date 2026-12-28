import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { CalendarClock, Pill, Plus, Trash2 } from "lucide-react";
import {
  commandErrorMessage,
  deleteMedication,
  listMedications,
  saveMedication,
} from "@/lib/commands";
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
  const { t } = useTranslation();
  const [medications, setMedications] = useState<MedicationDto[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [isFormOpen, setIsFormOpen] = useState(false);
  const [editing, setEditing] = useState<MedicationDto | null>(null);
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
    try {
      await deleteMedication(medication.id);
      await loadMedications();
      onChanged?.();
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  };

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
        />
      ) : isLoading ? (
        <p className="text-sm text-(--color-muted)">...</p>
      ) : medications.length === 0 ? (
        <p className="rounded-2xl border border-dashed border-(--color-border) p-6 text-center text-sm text-(--color-muted)">
          {t("meds.empty")}
        </p>
      ) : (
        <ul className="space-y-2 lg:grid lg:grid-cols-2 lg:gap-2 lg:space-y-0">
          {medications.map((medication) => (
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
                        <CalendarClock className="size-3" aria-hidden="true" />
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
                <div className="flex shrink-0 items-center gap-1">
                  <button
                    type="button"
                    onClick={() => openEdit(medication)}
                    className="rounded-lg px-2 py-1 text-xs text-(--color-soft-text) hover:bg-(--color-surface-muted)"
                  >
                    {t("meds.edit")}
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleDelete(medication)}
                    aria-label={t("meds.delete")}
                    className="rounded-lg p-2 text-(--color-subtle-text) hover:bg-(--color-danger-soft) hover:text-(--color-danger)"
                  >
                    <Trash2 className="size-4" aria-hidden="true" />
                  </button>
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
