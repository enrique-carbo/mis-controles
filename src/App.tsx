import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  Activity,
  CalendarDays,
  ClipboardList,
  FileText,
  Lock,
  Pill,
  Sun,
} from "lucide-react";
import logoUrl from "@/assets/logo.svg";
import { BackupPanel } from "@/features/backup/BackupPanel";
import { ExportReport } from "@/features/export/ExportReport";
import { BmiCard } from "@/features/measurements/BmiCard";
import { MembersPanel } from "@/features/members/MembersPanel";
import { DailyLogger } from "@/features/measurements/DailyLogger";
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

type Tab =
  | "today"
  | "medications"
  | "history"
  | "log"
  | "vitals"
  | "report";

const NAV_ITEMS: Array<{ id: Tab; icon: typeof Sun; labelKey: string }> = [
  { id: "today", icon: Sun, labelKey: "nav.today" },
  { id: "medications", icon: Pill, labelKey: "nav.medications" },
  { id: "history", icon: CalendarDays, labelKey: "nav.history" },
  { id: "log", icon: Activity, labelKey: "nav.log" },
  { id: "vitals", icon: ClipboardList, labelKey: "nav.vitals" },
  { id: "report", icon: FileText, labelKey: "nav.report" },
];

function App() {
  const { t } = useTranslation();
  const [booting, setBooting] = useState(true);
  const [initialized, setInitialized] = useState(false);
  const [session, setSession] = useState<SessionInfo | null>(null);
  const [tab, setTab] = useState<Tab>("today");
  const [medsRefreshKey, setMedsRefreshKey] = useState(0);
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
        <p className="text-sm text-red-600">{t("vault.loadError")}</p>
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

  return (
    <div className="mx-auto flex min-h-dvh max-w-md flex-col px-4 pb-24 pt-6">
      <header className="mb-5 flex items-start justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <img src={logoUrl} alt="" aria-hidden="true" className="size-10 shrink-0" />
          <div>
            <h1 className="text-xl font-semibold">{t("app.title")}</h1>
            <p className="text-xs text-(--color-muted)">
              {session.displayName}
            </p>
            <p className="text-[11px] text-(--color-muted)">
              {session.memberName} · {t(`roles.${session.role}`)}
            </p>
          </div>
        </div>
        <button
          type="button"
          onClick={() => void handleLock()}
          aria-label={t("nav.lock")}
          className="flex items-center gap-1.5 rounded-xl border border-(--color-border) px-2.5 py-2 text-xs text-(--color-muted)"
        >
          <Lock className="size-3.5" aria-hidden="true" />
          {t("nav.lock")}
        </button>
      </header>

      <main className="flex-1">
        {tab === "today" && (
          <div className="space-y-4">
            <BmiCard session={session} />
            <MedicationLog
              refreshKey={medsRefreshKey}
              canRecord={canRecord}
            />
            {isAdmin && (
              <PatientProfileCard session={session} onUpdated={setSession} />
            )}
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
        {tab === "report" && (
          <div className="space-y-4">
            <ExportReport />
            {isAdmin && (
              <>
                <MembersPanel session={session} />
                <BackupPanel />
              </>
            )}
          </div>
        )}
      </main>

      <nav className="fixed inset-x-0 bottom-0 z-10 border-t border-(--color-border) bg-(--color-surface) pb-[env(safe-area-inset-bottom)]">
        <div className="mx-auto grid max-w-md grid-cols-6">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => setTab(item.id)}
                className={`flex min-h-14 flex-col items-center justify-center gap-0.5 text-[11px] ${
                  active ? "text-(--color-primary)" : "text-slate-400"
                }`}
              >
                <Icon className="size-5" aria-hidden="true" />
                {t(item.labelKey)}
              </button>
            );
          })}
        </div>
      </nav>
    </div>
  );
}

export default App;
