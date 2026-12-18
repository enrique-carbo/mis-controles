import { invoke } from "@tauri-apps/api/core";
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
  PatientSex,
  PlatformInfo,
  RestoreBackupInput,
  SessionInfo,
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

export const deleteMedication = (id: string) =>
  invokeCommand<boolean>("delete_medication", { id });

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

export const exportReportPdf = (input: ExportReportInput) =>
  invokeCommand<ExportReportResult>("export_report_pdf", { input });

export const createBackup = () =>
  invokeCommand<BackupResult>("create_backup");

export const restoreBackup = (input: RestoreBackupInput) =>
  invokeCommand<SessionInfo>("restore_backup", { input });

export const regenerateRecoveryPhrase = () =>
  invokeCommand<string>("regenerate_recovery_phrase");

export const recoverVaultWithPhrase = (phrase: string, newPin: string) =>
  invokeCommand<SessionInfo>("recover_vault_with_phrase", { phrase, newPin });

export const platformInfo = () =>
  invokeCommand<PlatformInfo>("platform_info");

export const shareReportPdf = (path: string, title?: string) =>
  invokeCommand<void>("share_report_pdf", { input: { path, title } });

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

export function commandErrorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error && typeof error === "object" && "message" in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === "string") return message;
  }
  return "Ocurrió un error inesperado.";
}
