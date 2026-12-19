import { Activity, Circle, Droplets, HeartPulse, Ruler, Weight, Wind } from "lucide-react";
import i18n from "@/i18n";
import type { CategoryDefinition, VariableDefinition } from "@/types";

export const CATEGORIES = {
  metabolic: {
    id: "metabolic",
    labelKey: "categories.metabolic",
    descriptionKey: "categories.metabolic",
    emoji: "🩸",
    color: "purple",
  },
  cardiology: {
    id: "cardiology",
    labelKey: "categories.cardiology",
    descriptionKey: "categories.cardiology",
    emoji: "❤️",
    color: "red",
  },
  anthropometric: {
    id: "anthropometric",
    labelKey: "categories.anthropometric",
    descriptionKey: "categories.anthropometric",
    emoji: "⚖️",
    color: "green",
  },
  pulmonology: {
    id: "pulmonology",
    labelKey: "categories.pulmonology",
    descriptionKey: "categories.pulmonology",
    emoji: "🫁",
    color: "blue",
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
    category: "cardiology",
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
    id: "glucose",
    labelKey: "variables.glucose.label",
    category: "metabolic",
    inputType: "number",
    unit: "mg/dL",
    icon: Droplets,
    validation: { min: 20, max: 600, step: 1 },
  },
  {
    id: "heart_rate",
    labelKey: "variables.heart_rate.label",
    category: "cardiology",
    inputType: "number",
    unit: "lpm",
    icon: Activity,
    validation: { min: 30, max: 250 },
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
    id: "oxygen_saturation",
    labelKey: "variables.oxygen_saturation.label",
    category: "pulmonology",
    inputType: "number",
    unit: "%",
    icon: Wind,
    validation: { min: 50, max: 100, step: 1 },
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
