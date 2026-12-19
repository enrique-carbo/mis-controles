import { useCallback, useEffect, useState, type SubmitEvent } from "react";
import { useTranslation } from "react-i18next";
import { StickyNote } from "lucide-react";
import {
  commandErrorMessage,
  createNote,
  listNotes,
} from "@/lib/commands";
import type { NoteDto } from "@/types";

interface NotesPanelProps {
  readOnly?: boolean;
}

function formatNoteDate(iso: string, language: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(language, {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function NotesPanel({ readOnly = false }: NotesPanelProps) {
  const { t, i18n } = useTranslation();
  const [notes, setNotes] = useState<NoteDto[]>([]);
  const [text, setText] = useState("");
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [status, setStatus] = useState<{
    kind: "success" | "error";
    text: string;
  } | null>(null);

  const load = useCallback(async () => {
    try {
      setError(null);
      setNotes(await listNotes());
    } catch (err) {
      setError(commandErrorMessage(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const handleSubmit = async (event: SubmitEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmed = text.trim();
    if (!trimmed) return;
    setError(null);
    setStatus(null);
    setBusy(true);
    try {
      await createNote(trimmed);
      setText("");
      setStatus({ kind: "success", text: t("notes.saved") });
      await load();
    } catch (err) {
      setStatus({ kind: "error", text: commandErrorMessage(err) });
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="space-y-4">
      <div className="space-y-3 rounded-2xl border border-(--color-border) bg-(--color-surface) p-4">
        <h2 className="flex items-center gap-2 text-lg font-semibold">
          <StickyNote className="size-5" aria-hidden="true" />
          {t("notes.title")}
        </h2>
        <p className="text-xs text-(--color-muted)">{t("notes.subtitle")}</p>

        {readOnly ? (
          <p className="rounded-lg bg-(--color-surface-muted) p-2 text-xs text-(--color-muted)">
            {t("notes.readOnly")}
          </p>
        ) : (
          <form onSubmit={handleSubmit} className="space-y-3">
            <textarea
              rows={3}
              value={text}
              onChange={(e) => setText(e.target.value)}
              placeholder={t("notes.placeholder")}
              aria-label={t("notes.placeholder")}
              className="w-full rounded-lg border border-(--color-border) bg-transparent px-3 py-2 text-sm text-(--color-text)"
            />
            <button
              type="submit"
              disabled={busy || !text.trim()}
              className="w-full rounded-xl bg-(--color-primary) py-2.5 text-sm font-medium text-(--color-primary-foreground) disabled:opacity-50"
            >
              {busy ? t("notes.saving") : t("notes.save")}
            </button>
          </form>
        )}

        {status && (
          <p
            role="status"
            className={`text-xs ${
              status.kind === "error"
                ? "text-(--color-danger)"
                : "text-(--color-success)"
            }`}
          >
            {status.text}
          </p>
        )}
        {error && (
          <p role="alert" className="text-sm text-(--color-danger)">
            {error}
          </p>
        )}
      </div>

      {loading ? (
        <p className="text-sm text-(--color-muted)">...</p>
      ) : notes.length === 0 ? (
        <p className="rounded-2xl border border-dashed border-(--color-border) p-6 text-center text-sm text-(--color-muted)">
          {t("notes.empty")}
        </p>
      ) : (
        <ul className="space-y-2">
          {notes.map((note) => (
            <li
              key={note.eventId}
              className="space-y-1.5 rounded-2xl border border-(--color-border) bg-(--color-surface) p-3"
            >
              <p className="whitespace-pre-wrap break-words text-sm">
                {note.text}
              </p>
              <p className="text-xs text-(--color-muted)">
                {formatNoteDate(note.createdAt, i18n.language)}
                {note.recordedBy
                  ? ` · ${t("report.recordedBy")}: ${note.recordedBy}`
                  : ""}
              </p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
