import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { appVersion } from "@/lib/commands";

interface AppVersionProps {
  className?: string;
}

export function AppVersion({ className = "" }: AppVersionProps) {
  const { t } = useTranslation();
  const [version, setVersion] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void appVersion()
      .then((value) => {
        if (!cancelled) setVersion(value);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);

  if (!version) return null;
  return (
    <p
      title={t("app.version", { version })}
      aria-label={t("app.version", { version })}
      className={`text-[10px] text-(--color-muted) ${className}`}
    >
      v{version}
    </p>
  );
}
