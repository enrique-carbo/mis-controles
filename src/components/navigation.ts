import {
  Activity,
  CalendarDays,
  ClipboardList,
  FileText,
  Pill,
  StickyNote,
  Sun,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";

export type Tab =
  | "today"
  | "medications"
  | "history"
  | "log"
  | "vitals"
  | "notes"
  | "report";

export interface NavItem {
  id: Tab;
  icon: LucideIcon;
  labelKey: string;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "today", icon: Sun, labelKey: "nav.today" },
  { id: "medications", icon: Pill, labelKey: "nav.medications" },
  { id: "history", icon: CalendarDays, labelKey: "nav.history" },
  { id: "log", icon: Activity, labelKey: "nav.log" },
  { id: "vitals", icon: ClipboardList, labelKey: "nav.vitals" },
  { id: "notes", icon: StickyNote, labelKey: "nav.notes" },
  { id: "report", icon: FileText, labelKey: "nav.report" },
];

/** Accesos principales de la barra inferior móvil (5 botones). */
export const PRIMARY_NAV_ITEMS: NavItem[] = NAV_ITEMS.filter(
  (item) => item.id !== "notes" && item.id !== "report",
);
