import { useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import type { PatientSex } from "@/types";

export interface SetupOrUnlockValues {
  pin: string;
  displayName: string;
  sex: PatientSex | "";
  birthDate: string;
}

interface SetupOrUnlockFormProps {
  initialized: boolean;
  busy: boolean;
  error: string | null;
  hidden?: boolean;
  onSubmit: (values: SetupOrUnlockValues) => void;
}

export function SetupOrUnlockForm({
  initialized,
  busy,
  error,
  hidden = false,
  onSubmit,
}: SetupOrUnlockFormProps) {
  const { t } = useTranslation();
  const [pin, setPin] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [sex, setSex] = useState<PatientSex | "">("");
  const [birthDate, setBirthDate] = useState("");

  const handleSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    onSubmit({ pin, displayName, sex, birthDate });
  };

  return (
    <form
      onSubmit={handleSubmit}
      className={`space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4 ${
        hidden ? "hidden" : ""
      }`}
    >
      {!initialized && (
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
                onChange={(e) => setSex(e.target.value as PatientSex | "")}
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
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}

      <button
        type="submit"
        disabled={busy}
        className="w-full rounded-xl bg-(--color-primary) py-3 font-medium text-(--color-primary-foreground) disabled:opacity-50"
      >
        {busy
          ? t("vault.working")
          : initialized
            ? t("vault.unlock")
            : t("vault.create")}
      </button>
    </form>
  );
}
