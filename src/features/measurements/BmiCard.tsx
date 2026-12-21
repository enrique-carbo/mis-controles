import { useCallback, useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Circle, Ruler, Weight } from "lucide-react";
import { getVariableById } from "@/config/variables";
import {
  commandErrorMessage,
  listMeasurements,
  logMeasurements,
} from "@/lib/commands";
import type { MeasurementEntryInput, SessionInfo } from "@/types";
import { buildMeasurementSnapshot } from "./snapshot";

interface BmiCardProps {
  session: SessionInfo;
}

function parsePositive(value: string): number | null {
  if (value.trim() === "") return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
}

export function BmiCard({ session }: BmiCardProps) {
  const { t } = useTranslation();
  const canRecord = session.role === "admin" || session.role === "editor";
  const [latestWeight, setLatestWeight] = useState<number | null>(null);
  const [storedHeight, setStoredHeight] = useState<number | null>(null);
  const [storedWaist, setStoredWaist] = useState<number | null>(null);
  const [heightInput, setHeightInput] = useState("");
  const [editingHeight, setEditingHeight] = useState(false);
  const [waistInput, setWaistInput] = useState("");
  const [isSaving, setIsSaving] = useState(false);
  const [status, setStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  const load = useCallback(async () => {
    try {
      const [weights, heights, waists] = await Promise.all([
        listMeasurements(undefined, undefined, "weight"),
        listMeasurements(undefined, undefined, "height"),
        listMeasurements(undefined, undefined, "waist_circumference"),
      ]);
      const weight = weights[0]?.values.value;
      setLatestWeight(typeof weight === "number" ? weight : null);
      const height = heights[0]?.values.value;
      if (typeof height === "number") {
        setStoredHeight(height);
        setHeightInput((current) => (current === "" ? String(height) : current));
      }
      const waist = waists[0]?.values.value;
      if (typeof waist === "number") {
        setStoredWaist(waist);
        setWaistInput((current) => (current === "" ? String(waist) : current));
      }
    } catch {
      // La tarjeta muestra los estados vacíos si no se pueden cargar datos.
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const heightValue = useMemo(() => parsePositive(heightInput), [heightInput]);
  const waistValue = useMemo(() => parsePositive(waistInput), [waistInput]);

  const bmi = useMemo(() => {
    if (latestWeight === null || heightValue === null) return null;
    const meters = heightValue / 100;
    return latestWeight / (meters * meters);
  }, [latestWeight, heightValue]);

  const ica = useMemo(() => {
    if (waistValue === null || heightValue === null) return null;
    return waistValue / heightValue;
  }, [waistValue, heightValue]);

  const hasChanges =
    (heightValue !== null && heightValue !== storedHeight) ||
    (waistValue !== null && waistValue !== storedWaist);

  const handleSaveMeasures = async () => {
    setStatus(null);
    if (heightValue === null) {
      setStatus({ kind: "error", text: t("bmi.invalidHeight") });
      return;
    }
    const entries: MeasurementEntryInput[] = [];
    const measuredAt = new Date().toISOString();

    if (heightValue !== storedHeight) {
      const heightVar = getVariableById("height");
      if (!heightVar) return;
      const validation = heightVar.validation;
      if (
        validation &&
        (heightValue < validation.min || heightValue > validation.max)
      ) {
        setStatus({ kind: "error", text: t("bmi.invalidHeight") });
        return;
      }
      entries.push({
        variableId: heightVar.id,
        values: { value: heightValue },
        snapshot: buildMeasurementSnapshot(heightVar, t),
      });
    }

    if (waistValue !== null && waistValue !== storedWaist) {
      const waistVar = getVariableById("waist_circumference");
      if (!waistVar) return;
      const validation = waistVar.validation;
      if (
        validation &&
        (waistValue < validation.min || waistValue > validation.max)
      ) {
        setStatus({ kind: "error", text: t("bmi.invalidWaist") });
        return;
      }
      entries.push({
        variableId: waistVar.id,
        values: { value: waistValue },
        snapshot: buildMeasurementSnapshot(waistVar, t),
      });
    }

    if (entries.length === 0) {
      setStatus({ kind: "error", text: t("bmi.noChanges") });
      return;
    }

    setIsSaving(true);
    try {
      await logMeasurements({ measuredAt, entries });
      setStatus({ kind: "success", text: t("bmi.saved") });
      await load();
      if (editingHeight) setEditingHeight(false);
    } catch (error) {
      setStatus({ kind: "error", text: commandErrorMessage(error) });
    } finally {
      setIsSaving(false);
    }
  };

  const startEditHeight = () => {
    if (storedHeight !== null) setHeightInput(String(storedHeight));
    setStatus(null);
    setEditingHeight(true);
  };

  const cancelEditHeight = () => {
    setHeightInput(storedHeight !== null ? String(storedHeight) : "");
    setStatus(null);
    setEditingHeight(false);
  };

  const waistReference =
    session.sex === "male"
      ? t("bmi.waistRefMale")
      : session.sex === "female"
        ? t("bmi.waistRefFemale")
        : t("bmi.waistRefOther");

  return (
    <section className="space-y-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
      <h2 className="flex items-center gap-2 text-lg font-semibold">
        <Ruler className="size-5" aria-hidden="true" />
        {t("bmi.title")}
      </h2>

      <div className="grid grid-cols-2 gap-3">
        <div className="flex flex-col gap-1 text-xs text-(--color-muted)">
          <span>{t("bmi.height")}</span>
          {storedHeight !== null && !editingHeight ? (
            <div className="flex items-center justify-between gap-2 rounded-lg border border-(--color-border) px-3 py-2 text-sm text-(--color-text)">
              <span>{storedHeight} cm</span>
              {canRecord && (
                <button
                  type="button"
                  onClick={startEditHeight}
                  className="text-xs font-medium text-(--color-primary) underline underline-offset-2"
                >
                  {t("bmi.editHeight")}
                </button>
              )}
            </div>
          ) : (
            <>
              <div className="relative">
                <input
                  type="number"
                  inputMode="decimal"
                  aria-label={t("bmi.height")}
                  min={50}
                  max={250}
                  step={0.1}
                  value={heightInput}
                  onChange={(e) => setHeightInput(e.target.value)}
                  placeholder="cm"
                  className="w-full rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 pr-10 text-sm text-(--color-text)"
                />
                <span className="absolute right-3 top-1/2 -translate-y-1/2 text-xs text-(--color-muted)">
                  cm
                </span>
              </div>
              {storedHeight !== null && (
                <button
                  type="button"
                  onClick={cancelEditHeight}
                  className="self-start text-[11px] text-(--color-muted) underline underline-offset-2"
                >
                  {t("bmi.cancelEdit")}
                </button>
              )}
            </>
          )}
        </div>

        <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
          {t("bmi.waist")}
          <div className="relative">
            <Circle
              className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-(--color-subtle-text)"
              aria-hidden="true"
            />
            <input
              type="number"
              inputMode="decimal"
              aria-label={t("bmi.waist")}
              min={30}
              max={250}
              step={0.1}
              value={waistInput}
              onChange={(e) => setWaistInput(e.target.value)}
              placeholder="cm"
              className="w-full rounded-lg border border-(--color-border) bg-transparent py-2.5 pl-9 pr-10 text-sm text-(--color-text)"
            />
            <span className="absolute right-3 top-1/2 -translate-y-1/2 text-xs text-(--color-muted)">
              cm
            </span>
          </div>
        </label>
      </div>

      <p className="text-[11px] text-(--color-muted)">
        {t("bmi.heightHint")}
      </p>

      <div className="flex flex-col gap-1 text-xs text-(--color-muted)">
        {t("bmi.weight")}
        <div className="flex items-center gap-2 rounded-lg border border-(--color-border) px-3 py-2.5 text-sm text-(--color-text)">
          <Weight className="size-4 text-(--color-icon)" aria-hidden="true" />
          {latestWeight === null ? (
            <span className="text-(--color-muted)">—</span>
          ) : (
            <span>{latestWeight} kg</span>
          )}
        </div>
      </div>

      {latestWeight === null ? (
        <p className="text-xs text-(--color-muted)">{t("bmi.noWeight")}</p>
      ) : bmi !== null ? (
        <p className="text-sm">
          <span className="text-(--color-muted)">{t("bmi.result")}: </span>
          <span className="text-lg font-semibold">{bmi.toFixed(1)}</span>
          <span className="ml-1 text-xs text-(--color-muted)">kg/m²</span>
        </p>
      ) : (
        <p className="text-xs text-(--color-muted)">{t("bmi.noHeight")}</p>
      )}

      {ica !== null ? (
        <div className="space-y-1 text-xs text-(--color-muted)">
          <p className="text-sm text-(--color-text)">
            {t("bmi.ica")}: <span className="font-semibold">{ica.toFixed(2)}</span>
          </p>
          <p>{t("bmi.icaRef")}</p>
        </div>
      ) : (
        <p className="text-xs text-(--color-muted)">{t("bmi.noWaist")}</p>
      )}

      <p className="text-xs text-(--color-muted)">{waistReference}</p>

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

      <button
        type="button"
        onClick={() => void handleSaveMeasures()}
        disabled={isSaving || !hasChanges || !canRecord}
        className="w-full rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
      >
        {isSaving ? t("bmi.saving") : t("bmi.saveMeasures")}
      </button>
    </section>
  );
}
