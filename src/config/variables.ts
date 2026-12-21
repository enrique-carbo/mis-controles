import {
  Activity,
  Circle,
  Droplets,
  Frown,
  Gauge,
  HeartPulse,
  Ruler,
  Smile,
  Thermometer,
  Weight,
  Wind,
} from "lucide-react";
import i18n from "@/i18n";
import type { CategoryDefinition, VariableDefinition } from "@/types";

export const CATEGORIES = {
  vital_signs: {
    id: "vital_signs",
    labelKey: "categories.vital_signs",
    descriptionKey: "categories.vital_signs",
    emoji: "🩺",
    color: "red",
  },
  anthropometric: {
    id: "anthropometric",
    labelKey: "categories.anthropometric",
    descriptionKey: "categories.anthropometric",
    emoji: "⚖️",
    color: "green",
  },
  metabolic: {
    id: "metabolic",
    labelKey: "categories.metabolic",
    descriptionKey: "categories.metabolic",
    emoji: "🩸",
    color: "purple",
  },
  subjective: {
    id: "subjective",
    labelKey: "categories.subjective",
    descriptionKey: "categories.subjective",
    emoji: "🧠",
    color: "pink",
  },
} as const satisfies Record<string, CategoryDefinition>;

// Catálogo inicial. Para sumar una métrica nueva alcanza con agregar una entrada
// acá y sus textos en locales/es.json y locales/en.json; la UI y el núcleo son genéricos.
export const CLINICAL_VARIABLES: VariableDefinition[] = [
  {
    id: "blood_pressure",
    labelKey: "variables.blood_pressure.label",
    category: "vital_signs",
    inputType: "composite",
    icon: HeartPulse,
    subFields: [
      {
        key: "sys",
        labelKey: "variables.blood_pressure.sys",
        unit: "mmHg",
        validation: { min: 50, max: 250 },
      },
      {
        key: "dia",
        labelKey: "variables.blood_pressure.dia",
        unit: "mmHg",
        validation: { min: 30, max: 150 },
      },
    ],
  },
  {
    id: "heart_rate",
    labelKey: "variables.heart_rate.label",
    category: "vital_signs",
    inputType: "number",
    unit: "lpm",
    icon: Activity,
    validation: { min: 30, max: 250 },
  },
  {
    id: "respiratory_rate",
    labelKey: "variables.respiratory_rate.label",
    category: "vital_signs",
    inputType: "number",
    unit: "rpm",
    icon: Wind,
    validation: { min: 8, max: 60 },
  },
  {
    id: "temperature",
    labelKey: "variables.temperature.label",
    category: "vital_signs",
    inputType: "number",
    unit: "°C",
    icon: Thermometer,
    validation: { min: 34, max: 43, step: 0.1 },
  },
  {
    id: "oxygen_saturation",
    labelKey: "variables.oxygen_saturation.label",
    category: "vital_signs",
    inputType: "number",
    unit: "%",
    icon: Gauge,
    validation: { min: 50, max: 100, step: 1 },
  },
  {
    id: "weight",
    labelKey: "variables.weight.label",
    category: "anthropometric",
    inputType: "number",
    unit: "kg",
    icon: Weight,
    validation: { min: 10, max: 200, step: 0.1 },
  },
  {
    id: "height",
    labelKey: "variables.height.label",
    category: "anthropometric",
    inputType: "number",
    unit: "cm",
    icon: Ruler,
    validation: { min: 50, max: 250, step: 0.1 },
    constant: true,
  },
  {
    id: "waist_circumference",
    labelKey: "variables.waist_circumference.label",
    category: "anthropometric",
    inputType: "number",
    unit: "cm",
    icon: Circle,
    validation: { min: 30, max: 250, step: 0.1 },
  },
  {
    id: "glucose",
    labelKey: "variables.glucose.label",
    category: "metabolic",
    inputType: "number",
    unit: "mg/dL",
    icon: Droplets,
    validation: { min: 20, max: 600, step: 1 },
  },
  {
    id: "pain",
    labelKey: "variables.pain.label",
    category: "subjective",
    inputType: "range",
    unit: "/10",
    icon: Frown,
    validation: { min: 1, max: 10, step: 1 },
  },
  {
    id: "mood",
    labelKey: "variables.mood.label",
    category: "subjective",
    inputType: "range",
    unit: "/5",
    icon: Smile,
    validation: { min: 1, max: 5, step: 1 },
  },
];

export const getVariableById = (id: string) =>
  CLINICAL_VARIABLES.find((variable) => variable.id === id);

export const getCategory = (categoryId: string) =>
  CATEGORIES[categoryId as keyof typeof CATEGORIES];

export const getCategoryLabel = (categoryId: string): string => {
  const category = getCategory(categoryId);
  return category ? i18n.t(category.labelKey) : categoryId;
};

export const getUniqueCategories = () => Object.values(CATEGORIES);
