import type { LucideIcon } from "lucide-react";

export type VariableInputType = "number" | "composite" | "range";

export interface VariableValidation {
  min: number;
  max: number;
  step?: number;
}

export interface VariableSubField {
  key: string;
  labelKey: string;
  unit: string;
  validation: VariableValidation;
}

export interface VariableDefinition {
  id: string;
  labelKey: string;
  category: string;
  inputType: VariableInputType;
  unit?: string;
  icon: LucideIcon;
  validation?: VariableValidation;
  subFields?: VariableSubField[];
  /** Variable constante (p. ej. altura): se carga una vez y se edita aparte. */
  constant?: boolean;
}

export interface CategoryDefinition {
  id: string;
  labelKey: string;
  descriptionKey: string;
  emoji: string;
  color: string;
}

export interface MeasurementSubFieldSnapshot {
  key: string;
  labelKey: string;
  label: string;
  unit?: string;
  validation?: VariableValidation;
}

export interface MeasurementSnapshot {
  variableId: string;
  labelKey: string;
  label: string;
  unit?: string;
  inputType: VariableInputType;
  validation?: VariableValidation;
  subFields: MeasurementSubFieldSnapshot[];
}

export interface MeasurementEntryInput {
  variableId: string;
  values: Record<string, number>;
  snapshot: MeasurementSnapshot;
}

export interface MeasurementLogInput {
  measuredAt: string;
  note?: string;
  entries: MeasurementEntryInput[];
}

export interface VaultStatus {
  initialized: boolean;
  unlocked: boolean;
}

export type PatientSex = "male" | "female" | "other";

export type MemberRole = "admin" | "editor" | "viewer";

export interface SessionInfo {
  profileId: string;
  displayName: string;
  timezone: string;
  sex: PatientSex | null;
  birthDate: string | null;
  memberId: string;
  memberName: string;
  role: MemberRole;
}

export interface MemberDto {
  id: string;
  displayName: string;
  role: MemberRole;
  revokedAt: string | null;
  createdAt: string;
}

export interface MemberChoice {
  id: string;
  displayName: string;
  role: MemberRole;
}

export type KeystoreUnlockResult =
  | { status: "unlocked"; session: SessionInfo }
  | { status: "choose_member"; members: MemberChoice[] };

export type BiometricUnlockPolicy = "disabled" | "admin_only" | "any_member";

export interface InitVaultResult {
  session: SessionInfo;
  recoveryPhrase: string;
}

export interface BackupResult {
  path: string;
  filename: string;
  sizeBytes: number;
}

export type RestoreMethod = "pin" | "phrase";

export interface RestoreBackupInput {
  backupBase64: string;
  method: RestoreMethod;
  secret: string;
  newPin?: string;
}

export interface PlatformInfo {
  isAndroid: boolean;
  keystoreAvailable: boolean;
  shareAvailable: boolean;
  biometricUnlockPolicy: BiometricUnlockPolicy;
}

export interface ScheduledDoseInput {
  time: string;
  dose?: string | null;
}

export type MedicationSchedule =
  | { kind: "daily"; times: ScheduledDoseInput[] }
  | { kind: "weekly"; days: Record<string, ScheduledDoseInput[]> }
  | { kind: "every_n_days"; everyDays: number; times: ScheduledDoseInput[] }
  | { kind: "single"; time: string };

export interface MedicationDto {
  id: string;
  profileId: string;
  name: string;
  dosage: string | null;
  schedule: MedicationSchedule;
  scheduleSummary: string;
  timezone: string;
  startDate: string;
  endDate: string | null;
  prescriber: string | null;
  instructions: string | null;
  toleranceMinutes: number;
  color: string | null;
  isTemporary: boolean;
  finishedAt: string | null;
  hasDoses: boolean;
}

export interface MedicationInput {
  id?: string;
  name: string;
  dosage?: string;
  schedule: MedicationSchedule;
  startDate: string;
  endDate?: string;
  prescriber?: string;
  instructions?: string;
  toleranceMinutes?: number;
  color?: string;
  isTemporary?: boolean;
}

export type DoseSlotStatus =
  | "pending"
  | "taken"
  | "late"
  | "omitted"
  | "unrecorded";

export interface DoseSlotDto {
  medicationId: string;
  medicationName: string;
  scheduledAt: string;
  status: DoseSlotStatus;
  overdue: boolean;
  expectedDose: string | null;
}

export interface AdherenceDto {
  expected: number;
  taken: number;
  late: number;
  omitted: number;
  pending: number;
  unrecorded: number;
  adherencePercent: number;
}

export interface DailyDosesDto {
  date: string;
  slots: DoseSlotDto[];
  summary: AdherenceDto;
}

export interface DoseRangeDto {
  slots: DoseSlotDto[];
  summary: AdherenceDto;
}

export interface DoseActionResult {
  eventId: string;
  status: "taken" | "late" | "omitted";
}

export interface LogMeasurementsResult {
  created: number;
}

export interface MeasurementSubFieldDto {
  key: string;
  label: string;
  unit: string | null;
}

export interface MeasurementDto {
  eventId: string;
  variableId: string;
  labelKey: string;
  label: string;
  unit: string | null;
  inputType: VariableInputType;
  values: Record<string, number>;
  subFields: MeasurementSubFieldDto[];
  measuredAt: string;
  note: string | null;
}

export interface NoteDto {
  eventId: string;
  text: string;
  createdAt: string;
  recordedBy: string | null;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string | null;
  publishedAt: string | null;
}

export interface ExportReportSections {
  medications: boolean;
  adherence: boolean;
  measurements: boolean;
  trends: boolean;
  notes: boolean;
}

export type ReportLanguage = "es" | "en";

export interface ExportReportInput {
  from: string;
  to: string;
  sections: ExportReportSections;
  language: ReportLanguage;
}

export interface ExportReportFile {
  path: string;
  filename: string;
  sizeBytes: number;
}

export interface ExportReportResult {
  pdf: ExportReportFile;
  markdown: ExportReportFile;
}
