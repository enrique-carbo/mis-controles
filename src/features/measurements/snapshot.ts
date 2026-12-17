import type { MeasurementSnapshot, VariableDefinition } from "@/types";

export function buildMeasurementSnapshot(
  variable: VariableDefinition,
  t: (key: string) => string,
): MeasurementSnapshot {
  return {
    variableId: variable.id,
    labelKey: variable.labelKey,
    label: t(variable.labelKey),
    unit: variable.unit,
    inputType: variable.inputType,
    validation: variable.validation,
    subFields: (variable.subFields ?? []).map((sub) => ({
      key: sub.key,
      labelKey: sub.labelKey,
      label: t(sub.labelKey),
      unit: sub.unit,
      validation: sub.validation,
    })),
  };
}
