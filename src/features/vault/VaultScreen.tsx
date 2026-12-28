import { useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { FileUp, Fingerprint } from "lucide-react";
import {
  commandErrorMessage,
  completeKeystoreUnlock,
  enableBiometricUnlock,
  initVault,
  platformInfo,
  recoverVaultWithPhrase,
  restoreBackup,
  unlockVault,
  unlockVaultWithKeystore,
} from "@/lib/commands";
import { fileToBase64 } from "@/lib/file";
import type {
  InitVaultResult,
  MemberChoice,
  PlatformInfo,
  RestoreMethod,
  SessionInfo,
} from "@/types";
import { KeystoreMemberForm } from "./KeystoreMemberForm";
import { RecoverVaultForm } from "./RecoverVaultForm";
import { RecoveryPhraseView } from "./RecoveryPhraseView";
import { RestoreBackupForm } from "./RestoreBackupForm";
import {
  SetupOrUnlockForm,
  type SetupOrUnlockValues,
} from "./SetupOrUnlockForm";
import { VaultLayout } from "./VaultLayout";

type ScreenMode =
  | "setup"
  | "unlock"
  | "recoveryPhrase"
  | "restore"
  | "recover";

interface VaultScreenProps {
  initialized: boolean;
  onUnlocked: (session: SessionInfo) => void;
}

export function VaultScreen({ initialized, onUnlocked }: VaultScreenProps) {
  const { t } = useTranslation();
  const [mode, setMode] = useState<ScreenMode>(
    initialized ? "unlock" : "setup",
  );
  const [pendingInit, setPendingInit] = useState<InitVaultResult | null>(null);
  const [phraseConfirmed, setPhraseConfirmed] = useState(false);

  const [backupFile, setBackupFile] = useState<File | null>(null);
  const [restoreMethod, setRestoreMethod] = useState<RestoreMethod>("pin");
  const [restoreSecret, setRestoreSecret] = useState("");
  const [newPin, setNewPin] = useState("");
  const [phraseInput, setPhraseInput] = useState("");

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [platform, setPlatform] = useState<PlatformInfo | null>(null);
  const [keystoreMembers, setKeystoreMembers] = useState<
    MemberChoice[] | null
  >(null);

  useEffect(() => {
    let cancelled = false;
    void platformInfo()
      .then((info) => {
        if (!cancelled) setPlatform(info);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  const resetMessages = () => {
    setError(null);
  };

  const biometricAllowed =
    platform?.keystoreAvailable &&
    platform.biometricUnlockPolicy !== "disabled";

  const handleKeystoreUnlock = async () => {
    resetMessages();
    setBusy(true);
    try {
      const result = await unlockVaultWithKeystore();
      if (result.status === "unlocked") {
        onUnlocked(result.session);
        return;
      }
      setKeystoreMembers(result.members);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCompleteKeystoreUnlock = async (
    memberId: string,
    memberPin: string,
  ) => {
    resetMessages();
    setBusy(true);
    try {
      const session = await completeKeystoreUnlock(memberId, memberPin);
      setKeystoreMembers(null);
      onUnlocked(session);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleContinueFromPhrase = async (enableBiometric: boolean) => {
    if (!pendingInit) return;
    resetMessages();
    if (enableBiometric) {
      setBusy(true);
      try {
        await enableBiometricUnlock();
      } catch (err) {
        setError(commandErrorMessage(err));
        setBusy(false);
        return;
      }
      setBusy(false);
    }
    onUnlocked(pendingInit.session);
  };

  const handleSetupOrUnlock = async (values: SetupOrUnlockValues) => {
    resetMessages();
    if (values.pin.length < 6) {
      setError(t("vault.pinTooShort"));
      return;
    }
    setBusy(true);
    try {
      if (initialized) {
        const session = await unlockVault(values.pin);
        onUnlocked(session);
      } else {
        const result = await initVault(
          values.pin,
          values.displayName.trim() || undefined,
          Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
          values.sex || undefined,
          values.birthDate || undefined,
        );
        setPendingInit(result);
        setPhraseConfirmed(false);
        setMode("recoveryPhrase");
      }
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRestore = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    resetMessages();
    if (!backupFile) {
      setError(t("vault.restoreFileMissing"));
      return;
    }
    if (restoreMethod === "phrase" && newPin.length < 6) {
      setError(t("vault.pinTooShort"));
      return;
    }
    setBusy(true);
    try {
      const base64 = await fileToBase64(backupFile);
      const session = await restoreBackup({
        backupBase64: base64,
        method: restoreMethod,
        secret: restoreSecret,
        newPin: restoreMethod === "phrase" ? newPin : undefined,
      });
      setRestoreSecret("");
      setNewPin("");
      onUnlocked(session);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRecover = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    resetMessages();
    if (newPin.length < 6) {
      setError(t("vault.pinTooShort"));
      return;
    }
    setBusy(true);
    try {
      const session = await recoverVaultWithPhrase(
        phraseInput.trim(),
        newPin,
      );
      setPhraseInput("");
      setNewPin("");
      onUnlocked(session);
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  if (mode === "recoveryPhrase" && pendingInit) {
    return (
      <VaultLayout
        title={t("vault.phraseTitle")}
        subtitle={t("vault.phraseSubtitle")}
        titleClassName="text-xl font-semibold"
      >
        <RecoveryPhraseView
          phrase={pendingInit.recoveryPhrase}
          confirmed={phraseConfirmed}
          onConfirmedChange={setPhraseConfirmed}
          busy={busy}
          error={error}
          biometricAllowed={Boolean(biometricAllowed)}
          onContinue={(enableBiometric) =>
            void handleContinueFromPhrase(enableBiometric)
          }
        />
      </VaultLayout>
    );
  }

  const isRestore = mode === "restore";
  const isRecover = mode === "recover";

  return (
    <VaultLayout
      title={
        mode === "setup"
          ? t("vault.setupTitle")
          : mode === "unlock"
            ? t("vault.unlockTitle")
            : isRestore
              ? t("vault.restoreTitle")
              : t("vault.recoverTitle")
      }
      subtitle={
        mode === "setup"
          ? t("vault.setupSubtitle")
          : mode === "unlock"
            ? t("vault.unlockSubtitle")
            : isRestore
              ? t("vault.restoreSubtitle")
              : t("vault.recoverSubtitle")
      }
    >
      {isRestore ? (
        <RestoreBackupForm
          backupFile={backupFile}
          onBackupFileChange={setBackupFile}
          restoreMethod={restoreMethod}
          onRestoreMethodChange={setRestoreMethod}
          secret={restoreSecret}
          onSecretChange={setRestoreSecret}
          newPin={newPin}
          onNewPinChange={setNewPin}
          busy={busy}
          error={error}
          onSubmit={handleRestore}
          onBack={() => {
            resetMessages();
            setMode(initialized ? "unlock" : "setup");
          }}
        />
      ) : isRecover ? (
        <RecoverVaultForm
          phrase={phraseInput}
          onPhraseChange={setPhraseInput}
          newPin={newPin}
          onNewPinChange={setNewPin}
          busy={busy}
          error={error}
          onSubmit={handleRecover}
          onBack={() => {
            resetMessages();
            setMode("unlock");
          }}
        />
      ) : (
        <>
          {mode === "unlock" && biometricAllowed && !keystoreMembers && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleKeystoreUnlock()}
              className="flex w-full items-center justify-center gap-2 rounded-2xl border border-(--color-primary) bg-(--color-surface) py-3 font-medium disabled:opacity-50"
            >
              <Fingerprint className="size-5" aria-hidden="true" />
              {busy ? t("vault.working") : t("vault.unlockWithBiometric")}
            </button>
          )}

          {mode === "unlock" && keystoreMembers && (
            <KeystoreMemberForm
              key={keystoreMembers.map((m) => m.id).join(",")}
              members={keystoreMembers}
              busy={busy}
              error={error}
              onSubmit={(memberId, memberPin) =>
                void handleCompleteKeystoreUnlock(memberId, memberPin)
              }
              onCancel={() => {
                resetMessages();
                setKeystoreMembers(null);
              }}
            />
          )}

          <SetupOrUnlockForm
            initialized={initialized}
            busy={busy}
            error={error}
            hidden={mode === "unlock" && Boolean(keystoreMembers)}
            onSubmit={(values) => void handleSetupOrUnlock(values)}
          />

          <div className="flex flex-col gap-2 text-center text-xs">
            {initialized && (
              <button
                type="button"
                onClick={() => {
                  resetMessages();
                  setMode("recover");
                }}
                className="text-(--color-text) underline underline-offset-2"
              >
                {t("vault.forgotPin")}
              </button>
            )}
            <button
              type="button"
              onClick={() => {
                resetMessages();
                setMode("restore");
              }}
              className="flex items-center justify-center gap-1 text-(--color-soft-text)"
            >
              <FileUp className="size-3.5" aria-hidden="true" />
              {t("vault.restoreLink")}
            </button>
          </div>
        </>
      )}
    </VaultLayout>
  );
}
