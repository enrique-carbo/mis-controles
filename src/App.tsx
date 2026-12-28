import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Lock, Menu } from "lucide-react";
import logoUrl from "@/assets/logo.svg";
import { LanguageToggle } from "@/components/LanguageToggle";
import { ThemeToggle } from "@/components/ThemeToggle";
import { UpdateChecker } from "@/components/UpdateChecker";
import { AppVersion } from "@/components/AppVersion";
import { NavigationDrawer } from "@/components/NavigationDrawer";
import {
  PRIMARY_NAV_ITEMS,
  getVisibleNavItems,
  type Tab,
} from "@/components/navigation";
import { NotesPanel } from "@/features/notes/NotesPanel";
import { BackupPanel } from "@/features/backup/BackupPanel";
import { ExportReport } from "@/features/export/ExportReport";
import { BmiCard } from "@/features/measurements/BmiCard";
import { MembersPanel } from "@/features/members/MembersPanel";
import { DailyLogger } from "@/features/measurements/DailyLogger";
import { QuickMoodCard } from "@/features/measurements/QuickMoodCard";
import { MeasurementHistory } from "@/features/measurements/MeasurementHistory";
import { MedicationHistory } from "@/features/medications/MedicationHistory";
import { MedicationLog } from "@/features/medications/MedicationLog";
import { MedicationManager } from "@/features/medications/MedicationManager";
import { PatientProfileCard } from "@/features/vault/PatientProfileCard";
import { VaultScreen } from "@/features/vault/VaultScreen";
import {
  commandErrorMessage,
  lockVault,
  logMeasurements,
  vaultStatus,
} from "@/lib/commands";
import type { MeasurementLogInput, SessionInfo } from "@/types";

function App() {
  const { t } = useTranslation();
  const [booting, setBooting] = useState(true);
  const [initialized, setInitialized] = useState(false);
  const [session, setSession] = useState<SessionInfo | null>(null);
  const [tab, setTab] = useState<Tab>("today");
  const [medsRefreshKey, setMedsRefreshKey] = useState(0);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [bootError, setBootError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const status = await vaultStatus();
        if (!cancelled) setInitialized(status.initialized);
      } catch (error) {
        if (!cancelled) setBootError(commandErrorMessage(error));
      } finally {
        if (!cancelled) setBooting(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const handleLock = async () => {
    try {
      await lockVault();
    } finally {
      setSession(null);
      setTab("today");
      setDrawerOpen(false);
    }
  };

  const handleMeasurementSubmit = async (input: MeasurementLogInput) => {
    await logMeasurements(input);
  };

  if (booting) {
    return (
      <main className="mx-auto flex min-h-dvh max-w-md items-center justify-center px-4">
        <p className="text-sm text-(--color-muted)">...</p>
      </main>
    );
  }

  if (bootError) {
    return (
      <main className="mx-auto flex min-h-dvh max-w-md flex-col items-center justify-center gap-2 px-4 text-center">
        <p className="text-sm text-(--color-danger)">{t("vault.loadError")}</p>
        <p className="text-xs text-(--color-muted)">{bootError}</p>
      </main>
    );
  }

  if (!session) {
    return (
      <VaultScreen
        initialized={initialized}
        onUnlocked={(info) => {
          setSession(info);
          setInitialized(true);
        }}
      />
    );
  }

  const isAdmin = session.role === "admin";
  const canRecord = session.role === "admin" || session.role === "editor";
  const wideTab = tab === "today" || tab === "report";
  const isSecondaryTab = !PRIMARY_NAV_ITEMS.some((item) => item.id === tab);
  const navItems = getVisibleNavItems(session.role);

  return (
    <div className="min-h-dvh bg-(--color-bg) lg:flex">
      {/* Sidebar desktop (lg+); en móvil/tablet se mantiene la bottom nav */}
      <aside className="hidden lg:flex lg:w-60 lg:shrink-0 lg:flex-col lg:border-r lg:border-(--color-border) lg:bg-(--color-surface) lg:p-4">
        <div className="flex items-center gap-2.5 px-2">
          <img src={logoUrl} alt="" aria-hidden="true" className="size-10 shrink-0" />
          <div className="min-w-0">
            <h1 className="truncate text-lg font-semibold">{t("app.title")}</h1>
            <p className="truncate text-[11px] text-(--color-muted)">
              {session.displayName}
            </p>
          </div>
        </div>

        <nav className="mt-6 flex flex-1 flex-col gap-1">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id)}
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

        <div className="mt-4 space-y-2 border-t border-(--color-border) px-2 pt-3">
          <div className="flex items-center justify-between gap-2">
            <p className="truncate text-xs text-(--color-muted)">
              {session.memberName} · {t(`roles.${session.role}`)}
            </p>
            <div className="flex shrink-0 items-center gap-1">
              <LanguageToggle />
              <ThemeToggle />
            </div>
          </div>
          <UpdateChecker />
          <button
            type="button"
            onClick={() => void handleLock()}
            aria-label={t("nav.lock")}
            className="flex w-full items-center justify-center gap-1.5 rounded-xl border border-(--color-border) px-2.5 py-2 text-xs text-(--color-muted)"
          >
            <Lock className="size-3.5" aria-hidden="true" />
            {t("nav.lock")}
          </button>
          <AppVersion className="text-center" />
        </div>
      </aside>

      <div className="mx-auto flex min-h-dvh w-full max-w-md flex-col px-4 pb-[calc(8rem+env(safe-area-inset-bottom))] pt-6 lg:mx-0 lg:max-w-none lg:flex-1 lg:px-8 lg:pb-8 lg:pt-8">
        <div
          className={`mx-auto w-full lg:flex lg:min-h-full lg:flex-1 lg:flex-col ${
            wideTab ? "lg:max-w-5xl" : "lg:max-w-3xl"
          }`}
        >
          <header className="mb-5 flex items-center justify-between gap-2 lg:hidden">
            <div className="flex min-w-0 items-center gap-2">
              <button
                type="button"
                onClick={() => setDrawerOpen(true)}
                aria-label={t("nav.menu")}
                aria-expanded={drawerOpen}
                aria-controls="mobile-navigation-drawer"
                className={`shrink-0 rounded-lg border p-2 ${
                  isSecondaryTab
                    ? "border-(--color-primary) text-(--color-primary)"
                    : "border-(--color-border) text-(--color-muted)"
                }`}
              >
                <Menu className="size-4" aria-hidden="true" />
              </button>
              <img
                src={logoUrl}
                alt=""
                aria-hidden="true"
                className="size-9 shrink-0"
              />
              <div className="min-w-0">
                <h1 className="truncate text-lg font-semibold">
                  {t("app.title")}
                </h1>
                <p className="truncate text-xs text-(--color-muted)">
                  {session.displayName}
                </p>
                <p className="truncate text-[10px] text-(--color-muted)">
                  {session.memberName} · {t(`roles.${session.role}`)}
                </p>
              </div>
            </div>
            <button
              type="button"
              onClick={() => void handleLock()}
              aria-label={t("nav.lock")}
              title={t("nav.lock")}
              className="shrink-0 rounded-lg border border-(--color-border) p-2 text-(--color-muted)"
            >
              <Lock className="size-4" aria-hidden="true" />
            </button>
          </header>

          <main className="flex-1">
            {tab === "today" && (
              <div className="space-y-4 lg:grid lg:grid-cols-2 lg:items-start lg:gap-6 lg:space-y-0">
                <QuickMoodCard readOnly={!canRecord} />
                <MedicationLog
                  refreshKey={medsRefreshKey}
                  canRecord={canRecord}
                />
              </div>
            )}
            {tab === "medications" && (
              <MedicationManager
                canEdit={isAdmin}
                onChanged={() => setMedsRefreshKey((key) => key + 1)}
              />
            )}
            {tab === "history" && <MedicationHistory />}
            {tab === "log" && (
              <DailyLogger
                onSubmit={handleMeasurementSubmit}
                readOnly={!canRecord}
              />
            )}
            {tab === "vitals" && <MeasurementHistory />}
            {tab === "anthropometry" && <BmiCard session={session} />}
            {tab === "notes" && <NotesPanel readOnly={!canRecord} />}
            {tab === "profile" && isAdmin && (
              <PatientProfileCard session={session} onUpdated={setSession} />
            )}
            {tab === "report" && isAdmin && (
              <div className="space-y-4 lg:grid lg:grid-cols-2 lg:items-start lg:gap-6 lg:space-y-0">
                <ExportReport />
                {isAdmin && (
                  <div className="space-y-4">
                    <MembersPanel session={session} />
                    <BackupPanel />
                  </div>
                )}
              </div>
            )}
          </main>
        </div>

        <nav className="fixed inset-x-0 bottom-0 z-10 border-t border-(--color-border) bg-(--color-surface) pb-[env(safe-area-inset-bottom)] lg:hidden">
          <div className="mx-auto grid max-w-md grid-cols-5">
            {PRIMARY_NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const active = tab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setTab(item.id)}
                  className={`flex min-h-14 min-w-0 flex-col items-center justify-center gap-0.5 px-0.5 text-[11px] ${
                    active ? "text-(--color-primary)" : "text-(--color-subtle-text)"
                  }`}
                >
                  <Icon className="size-5 shrink-0" aria-hidden="true" />
                  <span className="w-full truncate text-center">
                    {t(item.labelKey)}
                  </span>
                </button>
              );
            })}
          </div>
        </nav>
      </div>

      <NavigationDrawer
        open={drawerOpen}
        activeTab={tab}
        session={session}
        onSelect={setTab}
        onClose={() => setDrawerOpen(false)}
        onLock={() => void handleLock()}
      />
    </div>
  );
}

export default App;
