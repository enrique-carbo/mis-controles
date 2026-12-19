import { useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { UserRound } from "lucide-react";
import { commandErrorMessage, updateProfile } from "@/lib/commands";
import type { PatientSex, SessionInfo } from "@/types";

interface PatientProfileCardProps {
  session: SessionInfo;
  onUpdated: (session: SessionInfo) => void;
}

function calculateAge(birthDate: string | null): number | null {
  if (!birthDate) return null;
  const birth = new Date(`${birthDate}T00:00:00`);
  if (Number.isNaN(birth.getTime())) return null;
  const now = new Date();
  let age = now.getFullYear() - birth.getFullYear();
  const monthDiff = now.getMonth() - birth.getMonth();
  if (
    monthDiff < 0 ||
    (monthDiff === 0 && now.getDate() < birth.getDate())
  ) {
    age -= 1;
  }
  return age >= 0 ? age : null;
}

export function PatientProfileCard({
  session,
  onUpdated,
}: PatientProfileCardProps) {
  const { t } = useTranslation();
  const [displayName, setDisplayName] = useState(session.displayName);
  const [sex, setSex] = useState<PatientSex | "">(session.sex ?? "");
  const [birthDate, setBirthDate] = useState(session.birthDate ?? "");
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  useEffect(() => {
    setDisplayName(session.displayName);
    setSex(session.sex ?? "");
    setBirthDate(session.birthDate ?? "");
  }, [session]);

  const age = calculateAge(session.birthDate);

  const handleSubmit = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    setStatus(null);
    setBusy(true);
    try {
      const updated = await updateProfile({
        displayName: displayName.trim(),
        sex: sex || undefined,
        birthDate,
      });
      onUpdated(updated);
      setStatus({ kind: "success", text: t("profile.saved") });
    } catch (error) {
      setStatus({ kind: "error", text: commandErrorMessage(error) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
      <div className="flex items-center justify-between gap-2">
        <h2 className="flex items-center gap-2 text-lg font-semibold">
          <UserRound className="size-5" aria-hidden="true" />
          {t("profile.title")}
        </h2>
        {age !== null && (
          <span className="text-xs text-(--color-muted)">
            {t("profile.age", { age })}
          </span>
        )}
      </div>

      <form onSubmit={handleSubmit} className="space-y-3">
        <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
          {t("profile.name")}
          <input
            type="text"
            required
            value={displayName}
            onChange={(e) => setDisplayName(e.target.value)}
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm text-(--color-text)"
          />
        </label>
        <div className="grid grid-cols-2 gap-3">
          <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
            {t("profile.sex")}
            <select
              value={sex}
              onChange={(e) => setSex(e.target.value as PatientSex | "")}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm text-(--color-text)"
            >
              <option value="">{t("profile.sexUnset")}</option>
              <option value="male">{t("profile.sexMale")}</option>
              <option value="female">{t("profile.sexFemale")}</option>
              <option value="other">{t("profile.sexOther")}</option>
            </select>
          </label>
          <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
            {t("profile.birthDate")}
            <input
              type="date"
              value={birthDate}
              onChange={(e) => setBirthDate(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm text-(--color-text)"
            />
          </label>
        </div>

        {status && (
          <p
            role="status"
            className={`text-xs ${
              status.kind === "error" ? "text-(--color-danger)" : "text-(--color-success)"
            }`}
          >
            {status.text}
          </p>
        )}

        <button
          type="submit"
          disabled={busy}
          className="w-full rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
        >
          {busy ? t("profile.saving") : t("profile.save")}
        </button>
      </form>
    </section>
  );
}
