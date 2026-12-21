import {
  Activity,
  CalendarDays,
  ClipboardList,
  FileText,
  Pill,
  Ruler,
  StickyNote,
  Sun,
  UserRound,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { MemberRole } from "@/types";

export type Tab =
  | "today"
  | "medications"
  | "history"
  | "log"
  | "vitals"
  | "anthropometry"
  | "notes"
  | "report"
  | "profile";

export interface NavItem {
  id: Tab;
  icon: LucideIcon;
  labelKey: string;
  adminOnly?: boolean;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "today", icon: Sun, labelKey: "nav.today" },
  { id: "medications", icon: Pill, labelKey: "nav.medications" },
  { id: "history", icon: CalendarDays, labelKey: "nav.history" },
  { id: "log", icon: Activity, labelKey: "nav.log" },
  { id: "vitals", icon: ClipboardList, labelKey: "nav.vitals" },
  { id: "anthropometry", icon: Ruler, labelKey: "nav.anthropometry" },
  { id: "notes", icon: StickyNote, labelKey: "nav.notes" },
  { id: "report", icon: FileText, labelKey: "nav.report", adminOnly: true },
  { id: "profile", icon: UserRound, labelKey: "nav.profile", adminOnly: true },
];

export function getVisibleNavItems(role: MemberRole): NavItem[] {
  return NAV_ITEMS.filter((item) => !item.adminOnly || role === "admin");
}

/** Accesos principales de la barra inferior móvil (5 botones). */
export const PRIMARY_NAV_ITEMS: NavItem[] = NAV_ITEMS.filter(
  (item) =>
    item.id === "today" ||
    item.id === "medications" ||
    item.id === "history" ||
    item.id === "log" ||
    item.id === "vitals",
);
