import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Lock, X } from "lucide-react";
import logoUrl from "@/assets/logo.svg";
import { AppVersion } from "@/components/AppVersion";
import { LanguageToggle } from "@/components/LanguageToggle";
import { ThemeToggle } from "@/components/ThemeToggle";
import { UpdateChecker } from "@/components/UpdateChecker";
import {
  getVisibleNavItems,
  type Tab,
} from "@/components/navigation";
import type { SessionInfo } from "@/types";

interface NavigationDrawerProps {
  open: boolean;
  activeTab: Tab;
  session: SessionInfo;
  onSelect: (tab: Tab) => void;
  onClose: () => void;
  onLock: () => void;
}

export function NavigationDrawer({
  open,
  activeTab,
  session,
  onSelect,
  onClose,
  onLock,
}: NavigationDrawerProps) {
  const { t } = useTranslation();
  const navItems = getVisibleNavItems(session.role);

  useEffect(() => {
    if (!open) return;
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    document.addEventListener("keydown", handleKey);
    return () => document.removeEventListener("keydown", handleKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      id="mobile-navigation-drawer"
      className="fixed inset-0 z-50 lg:hidden"
      role="dialog"
      aria-modal="true"
      aria-label={t("nav.menu")}
    >
      <div
        aria-hidden="true"
        onClick={onClose}
        className="absolute inset-0 bg-black/40"
      />
      <aside className="relative flex h-full w-72 max-w-[85vw] flex-col bg-(--color-surface) p-4 pb-[calc(1rem+env(safe-area-inset-bottom))] shadow-xl">
        <div className="flex items-center justify-between gap-2">
          <div className="flex min-w-0 items-center gap-2.5">
            <img
              src={logoUrl}
              alt=""
              aria-hidden="true"
              className="size-9 shrink-0"
            />
            <div className="min-w-0">
              <h2 className="truncate text-lg font-semibold">
                {t("app.title")}
              </h2>
              <p className="truncate text-[11px] text-(--color-muted)">
                {session.displayName}
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t("nav.closeMenu")}
            className="rounded-full p-1.5 text-(--color-muted) hover:bg-(--color-surface-muted)"
          >
            <X className="size-5" aria-hidden="true" />
          </button>
        </div>

        <nav className="mt-5 flex flex-1 flex-col gap-1 overflow-y-auto">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  onSelect(item.id);
                  onClose();
                }}
                className={`flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-left text-sm font-medium transition-colors ${
                  active
                    ? "bg-(--color-primary) text-(--color-primary-foreground)"
                    : "text-(--color-soft-text) hover:bg-(--color-surface-muted)"
                }`}
              >
                <Icon className="size-5 shrink-0" aria-hidden="true" />
                {t(item.labelKey)}
              </button>
            );
          })}
        </nav>

        <div className="mt-4 space-y-2 border-t border-(--color-border) pt-3">
          <p className="truncate text-xs text-(--color-muted)">
            {session.memberName} · {t(`roles.${session.role}`)}
          </p>
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-1">
              <LanguageToggle />
              <ThemeToggle />
            </div>
            <AppVersion />
          </div>
          <UpdateChecker />
          <button
            type="button"
            onClick={() => {
              onLock();
              onClose();
            }}
            aria-label={t("nav.lock")}
            className="flex w-full items-center justify-center gap-1.5 rounded-xl border border-(--color-border) px-2.5 py-2 text-xs text-(--color-muted)"
          >
            <Lock className="size-3.5" aria-hidden="true" />
            {t("nav.lock")}
          </button>
        </div>
      </aside>
    </div>
  );
}
