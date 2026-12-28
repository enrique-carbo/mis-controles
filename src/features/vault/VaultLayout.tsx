import type { ReactNode } from "react";
import logoUrl from "@/assets/logo.svg";
import { LanguageToggle } from "@/components/LanguageToggle";
import { ThemeToggle } from "@/components/ThemeToggle";
import { AppVersion } from "@/components/AppVersion";

interface VaultLayoutProps {
  title: string;
  subtitle: string;
  titleClassName?: string;
  children: ReactNode;
}

export function VaultLayout({
  title,
  subtitle,
  titleClassName = "text-2xl font-semibold",
  children,
}: VaultLayoutProps) {
  return (
    <main className="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-6 px-4 py-8">
      <div className="flex justify-end gap-2">
        <LanguageToggle />
        <ThemeToggle />
      </div>
      <div className="flex flex-col items-center gap-2 text-center">
        <img src={logoUrl} alt="MisControles" className="mx-auto size-20" />
        <h1 className={titleClassName}>{title}</h1>
        <p className="text-sm text-(--color-muted)">{subtitle}</p>
      </div>
      {children}
      <AppVersion className="text-center" />
    </main>
  );
}
