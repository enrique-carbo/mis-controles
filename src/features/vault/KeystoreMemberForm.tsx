import { useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import type { MemberChoice } from "@/types";

interface KeystoreMemberFormProps {
  members: MemberChoice[];
  busy: boolean;
  error: string | null;
  onSubmit: (memberId: string, pin: string) => void;
  onCancel: () => void;
}

export function KeystoreMemberForm({
  members,
  busy,
  error,
  onSubmit,
  onCancel,
}: KeystoreMemberFormProps) {
  const { t } = useTranslation();
  const [selectedMemberId, setSelectedMemberId] = useState(
    members[0]?.id ?? "",
  );
  const [memberPin, setMemberPin] = useState("");

  const handleSubmit = (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!selectedMemberId) return;
    onSubmit(selectedMemberId, memberPin);
  };

  return (
    <form
      onSubmit={handleSubmit}
      className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4"
    >
      <div>
        <h2 className="font-medium">{t("vault.chooseMemberTitle")}</h2>
        <p className="text-xs text-(--color-muted)">
          {t("vault.chooseMemberHint")}
        </p>
      </div>
      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("vault.member")}
        <select
          value={selectedMemberId}
          onChange={(e) => setSelectedMemberId(e.target.value)}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
        >
          {members.map((member) => (
            <option key={member.id} value={member.id}>
              {member.displayName} · {t(`roles.${member.role}`)}
            </option>
          ))}
        </select>
      </label>
      <label className="flex flex-col gap-1 text-sm font-medium">
        {t("vault.memberPin")}
        <input
          type="password"
          inputMode="numeric"
          required
          value={memberPin}
          onChange={(e) => setMemberPin(e.target.value)}
          className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2.5 text-sm font-normal"
        />
      </label>
      {error && (
        <p role="alert" className="text-sm text-(--color-danger)">
          {error}
        </p>
      )}
      <div className="flex gap-2">
        <button
          type="submit"
          disabled={busy}
          className="flex-1 rounded-xl bg-(--color-primary) py-3 font-medium text-(--color-primary-foreground) disabled:opacity-50"
        >
          {busy ? t("vault.working") : t("vault.enter")}
        </button>
        <button
          type="button"
          onClick={onCancel}
          className="rounded-xl border border-(--color-border) px-4 py-3 text-sm"
        >
          {t("vault.cancel")}
        </button>
      </div>
    </form>
  );
}
