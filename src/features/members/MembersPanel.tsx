import { useCallback, useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { ShieldCheck, UserPlus, Users } from "lucide-react";
import {
  commandErrorMessage,
  createMember,
  getBiometricPolicy,
  listMembers,
  resetMemberPin,
  revokeMember,
  setBiometricPolicy,
  updateMemberRole,
} from "@/lib/commands";
import type {
  BiometricUnlockPolicy,
  MemberDto,
  MemberRole,
  SessionInfo,
} from "@/types";

const ROLES: MemberRole[] = ["admin", "editor", "viewer"];

interface MembersPanelProps {
  session: SessionInfo;
}

export function MembersPanel({ session }: MembersPanelProps) {
  const { t } = useTranslation();
  const [members, setMembers] = useState<MemberDto[]>([]);
  const [name, setName] = useState("");
  const [role, setRole] = useState<MemberRole>("editor");
  const [pin, setPin] = useState("");
  const [policy, setPolicy] = useState<BiometricUnlockPolicy>("admin_only");
  const [policySaved, setPolicySaved] = useState<BiometricUnlockPolicy | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const [list, currentPolicy] = await Promise.all([
        listMembers(),
        getBiometricPolicy(),
      ]);
      setMembers(list);
      setPolicy(currentPolicy);
      setPolicySaved(currentPolicy);
    } catch (err) {
      setError(commandErrorMessage(err));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const run = async (action: () => Promise<void>, successText: string) => {
    setError(null);
    setStatus(null);
    setBusy(true);
    try {
      await action();
      setStatus(successText);
      await load();
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCreate = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    await run(async () => {
      await createMember(name.trim(), role, pin);
      setName("");
      setPin("");
    }, t("members.added"));
  };

  const handleResetPin = async (member: MemberDto) => {
    const nextPin = window.prompt(t("members.resetPrompt"));
    if (!nextPin) return;
    await run(
      () => resetMemberPin(member.id, nextPin),
      t("members.pinUpdated", { name: member.displayName }),
    );
  };

  const handleRevoke = async (member: MemberDto) => {
    if (!window.confirm(t("members.revokeConfirm", { name: member.displayName }))) {
      return;
    }
    await run(
      () => revokeMember(member.id).then(() => undefined),
      t("members.revokedStatus", { name: member.displayName }),
    );
  };

  const handleRoleChange = async (member: MemberDto, next: MemberRole) => {
    await run(
      () => updateMemberRole(member.id, next).then(() => undefined),
      t("members.roleUpdated", { name: member.displayName }),
    );
  };

  const handleSavePolicy = async () => {
    await run(async () => {
      await setBiometricPolicy(policy);
      setPolicySaved(policy);
    }, t("policy.saved"));
  };

  return (
    <div className="space-y-4">
      <section className="space-y-4 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <Users className="size-5" aria-hidden="true" />
            {t("members.title")}
          </h2>
          <p className="mt-1 text-sm text-(--color-muted)">
            {t("members.subtitle")}
          </p>
        </div>

        <div className="space-y-2">
          {members.map((member) => {
            const isSelf = member.id === session.memberId;
            const revoked = member.revokedAt !== null;
            return (
              <div
                key={member.id}
                className={`space-y-2 rounded-xl border border-(--color-border) p-3 ${
                  revoked ? "opacity-60" : ""
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <p className="truncate text-sm font-medium">
                      {member.displayName}
                      {isSelf && (
                        <span className="ml-1.5 text-xs text-(--color-muted)">
                          ({t("members.you")})
                        </span>
                      )}
                    </p>
                    <p className="text-xs text-(--color-muted)">
                      {revoked
                        ? t("members.revoked")
                        : t(`roles.${member.role}`)}
                    </p>
                  </div>
                  {!revoked && !isSelf && (
                    <select
                      value={member.role}
                      disabled={busy}
                      onChange={(e) =>
                        void handleRoleChange(
                          member,
                          e.target.value as MemberRole,
                        )
                      }
                      aria-label={t("members.roleFor", {
                        name: member.displayName,
                      })}
                      className="rounded-lg border border-(--color-border) bg-transparent px-2 py-1.5 text-xs"
                    >
                      {ROLES.map((value) => (
                        <option key={value} value={value}>
                          {t(`roles.${value}`)}
                        </option>
                      ))}
                    </select>
                  )}
                </div>
                {!revoked && !isSelf && (
                  <div className="flex gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleResetPin(member)}
                      className="rounded-lg border border-(--color-border) px-2.5 py-1.5 text-xs disabled:opacity-50"
                    >
                      {t("members.resetPin")}
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => void handleRevoke(member)}
                      className="rounded-lg px-2.5 py-1.5 text-xs text-(--color-danger) hover:bg-(--color-danger-soft) disabled:opacity-50"
                    >
                      {t("members.revoke")}
                    </button>
                  </div>
                )}
              </div>
            );
          })}
        </div>

        <form
          onSubmit={handleCreate}
          className="space-y-3 border-t border-(--color-border) pt-4"
        >
          <h3 className="flex items-center gap-1.5 text-sm font-medium">
            <UserPlus className="size-4" aria-hidden="true" />
            {t("members.addTitle")}
          </h3>
          <div className="grid grid-cols-2 gap-2">
            <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
              {t("members.name")}
              <input
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder={t("members.namePlaceholder")}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
              />
            </label>
            <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
              {t("members.role")}
              <select
                value={role}
                onChange={(e) => setRole(e.target.value as MemberRole)}
                className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
              >
                {ROLES.map((value) => (
                  <option key={value} value={value}>
                    {t(`roles.${value}`)}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
            {t("members.pin")}
            <input
              type="password"
              inputMode="numeric"
              minLength={6}
              required
              value={pin}
              onChange={(e) => setPin(e.target.value)}
              className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
            />
          </label>
          <button
            type="submit"
            disabled={busy}
            className="w-full rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
          >
            {busy ? t("members.adding") : t("members.add")}
          </button>
        </form>

        {status && (
          <p role="status" className="text-xs text-(--color-success)">
            {status}
          </p>
        )}
        {error && (
          <p role="alert" className="text-sm text-(--color-danger)">
            {error}
          </p>
        )}
      </section>

      <section className="space-y-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <ShieldCheck className="size-5" aria-hidden="true" />
            {t("policy.title")}
          </h2>
          <p className="mt-1 text-xs text-(--color-muted)">
            {t("policy.hint")}
          </p>
        </div>
        <label className="flex flex-col gap-1 text-xs text-(--color-muted)">
          {t("policy.label")}
          <select
            value={policy}
            onChange={(e) =>
              setPolicy(e.target.value as BiometricUnlockPolicy)
            }
            className="rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
          >
            <option value="disabled">{t("policy.disabled")}</option>
            <option value="admin_only">{t("policy.adminOnly")}</option>
            <option value="any_member">{t("policy.anyMember")}</option>
          </select>
        </label>
        <button
          type="button"
          disabled={busy || policy === policySaved}
          onClick={() => void handleSavePolicy()}
          className="w-full rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
        >
          {t("policy.save")}
        </button>
      </section>
    </div>
  );
}
