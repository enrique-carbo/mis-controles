import { useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { FileUp, Fingerprint, HeartPulse, KeyRound, Lock } from "lucide-react";
import {
  commandErrorMessage,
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
  PatientSex,
  PlatformInfo,
  RestoreMethod,
  SessionInfo,
} from "@/types";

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
  const [pin, setPin] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [sex, setSex] = useState<PatientSex | "">("");
  const [birthDate, setBirthDate] = useState("");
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

  const handleKeystoreUnlock = async () => {
    resetMessages();
    setBusy(true);
    try {
      const session = await unlockVaultWithKeystore();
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

  const handleSetupOrUnlock = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    resetMessages();
    if (pin.length < 6) {
      setError(t("vault.pinTooShort"));
      return;
    }
    setBusy(true);
    try {
      if (initialized) {
        const session = await unlockVault(pin);
        setPin("");
        onUnlocked(session);
      } else {
        const result = await initVault(
          pin,
          displayName.trim() || undefined,
          Intl.DateTimeFormat().resolvedOptions().timeZone || "UTC",
          sex || undefined,
          birthDate || undefined,
        );
        setPin("");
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
    const words = pendingInit.recoveryPhrase.split(" ");
    return (
      <main className="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-5 px-4 py-8">
        <div className="space-y-2 text-center">
          <div className="mx-auto flex size-14 items-center justify-center rounded-2xl bg-(--color-primary) text-white">
            <KeyRound className="size-7" aria-hidden="true" />
          </div>
          <h1 className="text-xl font-semibold">{t("vault.phraseTitle")}</h1>
          <p className="text-sm text-(--color-muted)">
            {t("vault.phraseSubtitle")}
          </p>
        </div>

        <ol className="grid grid-cols-3 gap-2 rounded-2xl border border-(--color-border) bg-(--color-surface) p-3 text-sm">
          {words.map((word, index) => (
            <li
              key={`${word}-${index}`}
              className="rounded-lg bg-slate-100 px-2 py-1.5 text-center font-mono text-xs"
            >
              <span className="mr-1 text-(--color-muted)">{index + 1}.</span>
              {word}
            </li>
          ))}
        </ol>

        <div className="rounded-xl border border-amber-200 bg-amber-50 p-3 text-xs text-amber-900">
          {t("vault.phraseWarning")}
        </div>

        <label className="flex items-start gap-2 text-sm">
          <input
            type="checkbox"
            checked={phraseConfirmed}
            onChange={(e) => setPhraseConfirmed(e.target.checked)}
            className="mt-0.5 size-4 accent-(--color-primary)"
          />
          {t("vault.phraseConfirm")}
        </label>

        {error && (
          <p role="alert" className="text-sm text-red-600">
            {error}
          </p>
        )}

        {platform?.keystoreAvailable && (
          <button
            type="button"
            disabled={!phraseConfirmed || busy}
            onClick={() => void handleContinueFromPhrase(true)}
            className="flex w-full items-center justify-center gap-2 rounded-xl border border-(--color-primary) py-3 font-medium disabled:opacity-50"
          >
            <Fingerprint className="size-4" aria-hidden="true" />
            {busy
              ? t("vault.working")
              : t("vault.enableBiometricAndContinue")}
          </button>
        )}

        <button
          type="button"
          disabled={!phraseConfirmed || busy}
          onClick={() => void handleContinueFromPhrase(false)}
          className={`w-full rounded-xl py-3 font-medium disabled:opacity-50 ${
            platform?.keystoreAvailable
              ? "border border-(--color-border)"
              : "bg-(--color-primary) text-white"
          }`}
        >
          {t("vault.continue")}
        </button>
      </main>
    );
  }

  const isRestore = mode === "restore";
  const isRecover = mode === "recover";

  return (
    <main className="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-6 px-4 py-8">
      <div className="flex flex-col items-center gap-2 text-center">
        <div className="flex size-14 items-center justify-center rounded-2xl bg-(--color-primary) text-white">
          {mode === "setup" ? (
            <HeartPulse className="size-7" aria-hidden="true" />
          ) : (
            <Lock className="size-7" aria-hidden="true" />
          )}
        </div>
        <h1 className="text-2xl font-semibold">
          {mode === "setup"
            ? t("vault.setupTitle")
            : mode === "unlock"
              ? t("vault.unlockTitle")
              : isRestore
                ? t("vault.restoreTitle")
                : t("vault.recoverTitle")}
        </h1>
        <p className="text-sm text-(--color-muted)">
          {mode === "setup"
            ? t("vault.setupSubtitle")
            : mode === "unlock"
              ? t("vault.unlockSubtitle")
              : isRestore
                ? t("vault.restoreSubtitle")
                : t("vault.recoverSubtitle")}
        </p>
      </div>

      {isRestore ? (
        <form
          onSubmit={handleRestore}
          className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
        >
          <label className="flex flex-col gap-1 text-sm font-medium">
            {t("vault.restoreFile")}
            <input
              type="file"
              accept=".zip,application/zip"
              onChange={(e) => setBackupFile(e.target.files?.[0] ?? null)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm"
            />
          </label>

          <div className="space-y-2">
            <span className="text-sm font-medium">
              {t("vault.restoreMethod")}
            </span>
            <div className="flex gap-4 text-sm">
              <label className="flex items-center gap-2">
                <input
                  type="radio"
                  name="restore-method"
                  checked={restoreMethod === "pin"}
                  onChange={() => setRestoreMethod("pin")}
                  className="accent-(--color-primary)"
                />
                {t("vault.restoreWithPin")}
              </label>
              <label className="flex items-center gap-2">
                <input
                  type="radio"
                  name="restore-method"
                  checked={restoreMethod === "phrase"}
                  onChange={() => setRestoreMethod("phrase")}
                  className="accent-(--color-primary)"
                />
                {t("vault.restoreWithPhrase")}
              </label>
            </div>
          </div>

          <label className="flex flex-col gap-1 text-sm font-medium">
            {restoreMethod === "pin"
              ? t("vault.pin")
              : t("vault.recoveryPhrase")}
            {restoreMethod === "phrase" ? (
              <textarea
                required
                rows={3}
                value={restoreSecret}
                onChange={(e) => setRestoreSecret(e.target.value)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm font-normal"
              />
            ) : (
              <input
                type="password"
                inputMode="numeric"
                required
                value={restoreSecret}
                onChange={(e) => setRestoreSecret(e.target.value)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
              />
            )}
          </label>

          {restoreMethod === "phrase" && (
            <label className="flex flex-col gap-1 text-sm font-medium">
              {t("vault.newPin")}
              <input
                type="password"
                inputMode="numeric"
                required
                minLength={6}
                value={newPin}
                onChange={(e) => setNewPin(e.target.value)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
              />
            </label>
          )}

          {error && (
            <p role="alert" className="text-sm text-red-600">
              {error}
            </p>
          )}

          <button
            type="submit"
            disabled={busy}
            className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-white disabled:opacity-50"
          >
            {busy ? t("vault.working") : t("vault.restoreAction")}
          </button>

          <button
            type="button"
            onClick={() => {
              resetMessages();
              setMode(initialized ? "unlock" : "setup");
            }}
            className="w-full text-center text-xs text-(--color-muted)"
          >
            {t("vault.back")}
          </button>
        </form>
      ) : isRecover ? (
        <form
          onSubmit={handleRecover}
          className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
        >
          <label className="flex flex-col gap-1 text-sm font-medium">
            {t("vault.recoveryPhrase")}
            <textarea
              required
              rows={3}
              value={phraseInput}
              onChange={(e) => setPhraseInput(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm font-normal"
            />
          </label>
          <label className="flex flex-col gap-1 text-sm font-medium">
            {t("vault.newPin")}
            <input
              type="password"
              inputMode="numeric"
              required
              minLength={6}
              value={newPin}
              onChange={(e) => setNewPin(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
            />
          </label>

          {error && (
            <p role="alert" className="text-sm text-red-600">
              {error}
            </p>
          )}

          <button
            type="submit"
            disabled={busy}
            className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-white disabled:opacity-50"
          >
            {busy ? t("vault.working") : t("vault.recoverAction")}
          </button>

          <button
            type="button"
            onClick={() => {
              resetMessages();
              setMode("unlock");
            }}
            className="w-full text-center text-xs text-(--color-muted)"
          >
            {t("vault.back")}
          </button>
        </form>
      ) : (
        <>
          {mode === "unlock" && platform?.keystoreAvailable && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleKeystoreUnlock()}
              className="flex w-full items-center justify-center gap-2 rounded-2xl border border-(--color-primary) bg-(--color-surface) py-3 font-medium disabled:opacity-50"
            >
              <Fingerprint className="size-5" aria-hidden="true" />
              {busy
                ? t("vault.working")
                : t("vault.unlockWithBiometric")}
            </button>
          )}

          <form
            onSubmit={handleSetupOrUnlock}
            className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
          >
            {mode === "setup" && (
              <>
                <label className="flex flex-col gap-1 text-sm font-medium">
                  {t("vault.displayName")}
                  <input
                    type="text"
                    value={displayName}
                    onChange={(e) => setDisplayName(e.target.value)}
                    placeholder={t("vault.displayNamePlaceholder")}
                    className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
                  />
                </label>
                <div className="grid grid-cols-2 gap-3">
                  <label className="flex flex-col gap-1 text-sm font-medium">
                    {t("vault.sex")}
                    <select
                      value={sex}
                      onChange={(e) =>
                        setSex(e.target.value as PatientSex | "")
                      }
                      className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
                    >
                      <option value="">{t("profile.sexUnset")}</option>
                      <option value="male">{t("profile.sexMale")}</option>
                      <option value="female">{t("profile.sexFemale")}</option>
                      <option value="other">{t("profile.sexOther")}</option>
                    </select>
                  </label>
                  <label className="flex flex-col gap-1 text-sm font-medium">
                    {t("vault.birthDate")}
                    <input
                      type="date"
                      value={birthDate}
                      onChange={(e) => setBirthDate(e.target.value)}
                      className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
                    />
                  </label>
                </div>
              </>
            )}

            <label className="flex flex-col gap-1 text-sm font-medium">
              {t("vault.pin")}
              <input
                type="password"
                inputMode="numeric"
                autoComplete="current-password"
                minLength={6}
                required
                value={pin}
                onChange={(e) => setPin(e.target.value)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
              />
            </label>

            {error && (
              <p role="alert" className="text-sm text-red-600">
                {error}
              </p>
            )}

            <button
              type="submit"
              disabled={busy}
              className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-white disabled:opacity-50"
            >
              {busy
                ? t("vault.working")
                : mode === "unlock"
                  ? t("vault.unlock")
                  : t("vault.create")}
            </button>
          </form>

          <div className="flex flex-col gap-2 text-center text-xs">
            {initialized && (
              <button
                type="button"
                onClick={() => {
                  resetMessages();
                  setMode("recover");
                }}
                className="text-slate-700 underline underline-offset-2"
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
              className="flex items-center justify-center gap-1 text-slate-600"
            >
              <FileUp className="size-3.5" aria-hidden="true" />
              {t("vault.restoreLink")}
            </button>
          </div>
        </>
      )}
    </main>
  );
}
