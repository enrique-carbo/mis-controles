import { invoke } from "@tauri-apps/api/core";
import i18n from "@/i18n";
import type {
  BackupResult,
  BiometricUnlockPolicy,
  DailyDosesDto,
  DoseActionResult,
  DoseRangeDto,
  ExportReportInput,
  ExportReportResult,
  InitVaultResult,
  KeystoreUnlockResult,
  LogMeasurementsResult,
  MeasurementDto,
  MeasurementLogInput,
  MedicationDto,
  MedicationInput,
  MemberDto,
  MemberRole,
  NoteDto,
  PatientSex,
  PlatformInfo,
  RestoreBackupInput,
  SessionInfo,
  UpdateCheckResult,
  VaultStatus,
} from "@/types";

/**
 * Único punto de entrada para invocar comandos Tauri desde el frontend.
 * Los wrappers tipados por comando viven acá.
 */
export async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  return invoke<T>(command, args);
}

export const vaultStatus = () => invokeCommand<VaultStatus>("vault_status");

export const initVault = (
  pin: string,
  displayName?: string,
  timezone?: string,
  sex?: PatientSex,
  birthDate?: string,
) =>
  invokeCommand<InitVaultResult>("init_vault", {
    pin,
    displayName,
    timezone,
    sex,
    birthDate,
  });

export const updateProfile = (input: {
  displayName?: string;
  sex?: PatientSex;
  birthDate?: string;
}) => invokeCommand<SessionInfo>("update_profile", input);

export const unlockVault = (pin: string) =>
  invokeCommand<SessionInfo>("unlock_vault", { pin });

export const lockVault = () => invokeCommand<void>("lock_vault");

export const getSession = () => invokeCommand<SessionInfo>("get_session");

export const listMedications = () =>
  invokeCommand<MedicationDto[]>("list_medications");

export const saveMedication = (input: MedicationInput) =>
  invokeCommand<MedicationDto>("save_medication", { input });

export const finishMedication = (id: string) =>
  invokeCommand<MedicationDto>("finish_medication", { id });

export const deleteMedication = (id: string) =>
  invokeCommand<boolean>("delete_medication", { id });

export const reactivateMedication = (id: string) =>
  invokeCommand<MedicationDto>("reactivate_medication", { id });

export const getDailyDoses = (date: string) =>
  invokeCommand<DailyDosesDto>("get_daily_doses", { date });

export const getDoseRange = (from: string, to: string) =>
  invokeCommand<DoseRangeDto>("get_dose_range", { from, to });

export const recordDoseTaken = (medicationId: string, scheduledAt: string) =>
  invokeCommand<DoseActionResult>("record_dose_taken", {
    medicationId,
    scheduledAt,
  });

export const recordDoseOmitted = (
  medicationId: string,
  scheduledAt: string,
  reason?: string,
) =>
  invokeCommand<DoseActionResult>("record_dose_omitted", {
    medicationId,
    scheduledAt,
    reason,
  });

export const logMeasurements = (input: MeasurementLogInput) =>
  invokeCommand<LogMeasurementsResult>("log_measurements", { input });

export const listMeasurements = (
  from?: string,
  to?: string,
  variableId?: string,
) =>
  invokeCommand<MeasurementDto[]>("list_measurements", {
    from,
    to,
    variableId,
  });

export const listNotes = () => invokeCommand<NoteDto[]>("list_notes");

export const createNote = (text: string) =>
  invokeCommand<NoteDto>("create_note", { input: { text } });

export const exportReport = (input: ExportReportInput) =>
  invokeCommand<ExportReportResult>("export_report", { input });

export const createBackup = () =>
  invokeCommand<BackupResult>("create_backup");

export const restoreBackup = (input: RestoreBackupInput) =>
  invokeCommand<SessionInfo>("restore_backup", { input });

export const regenerateRecoveryPhrase = () =>
  invokeCommand<string>("regenerate_recovery_phrase");

export const recoverVaultWithPhrase = (phrase: string, newPin: string) =>
  invokeCommand<SessionInfo>("recover_vault_with_phrase", { phrase, newPin });

export const appVersion = () => invokeCommand<string>("app_version");

export const checkForUpdate = () =>
  invokeCommand<UpdateCheckResult>("check_update");

export const openReleasePage = (url: string) =>
  invokeCommand<void>("open_release_page", { url });

export const platformInfo = () =>
  invokeCommand<PlatformInfo>("platform_info");

export const shareReportFile = (
  path: string,
  mimeType: string,
  title?: string,
) =>
  invokeCommand<void>("share_report_file", {
    input: { path, mimeType, title },
  });

export const shareReportPdf = (path: string, title?: string) =>
  shareReportFile(path, "application/pdf", title);

export const shareReportMarkdown = (path: string, title?: string) =>
  shareReportFile(path, "text/markdown", title);

export const enableBiometricUnlock = () =>
  invokeCommand<void>("enable_biometric_unlock");

export const disableBiometricUnlock = () =>
  invokeCommand<void>("disable_biometric_unlock");

export const unlockVaultWithKeystore = () =>
  invokeCommand<KeystoreUnlockResult>("unlock_vault_with_keystore");

export const completeKeystoreUnlock = (memberId: string, pin: string) =>
  invokeCommand<SessionInfo>("complete_keystore_unlock", {
    memberId,
    pin,
  });

export const listMembers = () =>
  invokeCommand<MemberDto[]>("list_members");

export const createMember = (
  displayName: string,
  role: MemberRole,
  pin: string,
) =>
  invokeCommand<MemberDto>("create_member", {
    displayName,
    role,
    pin,
  });

export const updateMemberRole = (memberId: string, role: MemberRole) =>
  invokeCommand<MemberDto>("update_member_role", { memberId, role });

export const resetMemberPin = (memberId: string, newPin: string) =>
  invokeCommand<void>("reset_member_pin", { memberId, newPin });

export const revokeMember = (memberId: string) =>
  invokeCommand<MemberDto>("revoke_member", { memberId });

export const getBiometricPolicy = () =>
  invokeCommand<BiometricUnlockPolicy>("get_biometric_policy");

export const setBiometricPolicy = (policy: BiometricUnlockPolicy) =>
  invokeCommand<BiometricUnlockPolicy>("set_biometric_policy", { policy });

const ERROR_KEYS: Record<string, string> = {
  invalid_pin: "errors.invalidPin",
  invalid_phrase: "errors.invalidPhrase",
  too_many_attempts: "errors.tooManyAttempts",
  member_revoked: "errors.memberRevoked",
  forbidden: "errors.forbidden",
  locked: "errors.locked",
  not_initialized: "errors.notInitialized",
  already_initialized: "errors.alreadyInitialized",
  no_recovery: "errors.noRecovery",
  invalid_backup: "errors.invalidBackup",
  unsupported_backup: "errors.unsupportedBackup",
  invalid_timezone: "errors.invalidTimezone",
  no_profile: "errors.noProfile",
  no_member: "errors.noMember",
  validation_error: "errors.validation",
  invalid_range: "errors.invalidRange",
  empty_sections: "errors.emptySections",
  invalid_date: "errors.invalidDate",
  invalid_datetime: "errors.invalidDatetime",
  invalid_time: "errors.invalidTime",
  invalid_id: "errors.invalidId",
  last_admin: "errors.lastAdmin",
  keystore_error: "errors.keystoreError",
  share_error: "errors.shareError",
  unavailable: "errors.unavailable",
  not_found: "errors.notFound",
  db_error: "errors.dbError",
  export_error: "errors.exportError",
  io_error: "errors.ioError",
  path_error: "errors.pathError",
  zip_error: "errors.zipError",
  crypto_error: "errors.cryptoError",
  update_error: "errors.updateError",
  has_history: "errors.hasHistory",
  finished: "errors.finished",
  already_finished: "errors.alreadyFinished",
  temporary_treatment: "errors.temporaryTreatment",
};

export function commandErrorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object") {
    const code =
      "code" in error && typeof error.code === "string" ? error.code : null;
    const message =
      "message" in error && typeof error.message === "string"
        ? error.message
        : null;
    if (code === "too_many_attempts") {
      const seconds = message?.match(/\d+/)?.[0];
      if (seconds) {
        return i18n.t("errors.tooManyAttempts", { seconds });
      }
    }
    const key = code ? ERROR_KEYS[code] : undefined;
    if (key) return i18n.t(key);
    if (message) return message;
  }
  return i18n.t("errors.unexpected");
}
