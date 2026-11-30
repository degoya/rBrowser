// A panel's `<html lang>` and `<title>` at run time (RB-110-19): its HTML entry starts with
// `lang="en"` and an English title; the `settings` message carries the UI language as
// `ui.language` (the panels window's bridge) and the texts the plugin's name, which mountPanel
// applies with every message.

/** A BCP 47 tag of letters and digits (`de`, `pt-BR`, `en-XA`). */
const TAG = /^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$/;

/** The UI language of a panel's settings; `en` for anything else. */
export function languageOf(settings: Record<string, unknown> | undefined): string {
  const value = settings?.['ui.language'];
  return typeof value === 'string' && TAG.test(value) ? value : 'en';
}

/** Sets `doc`'s language from `settings` and, when given, its title. */
export function applyDocument(doc: Document, settings: Record<string, unknown> | undefined, title?: string): void {
  doc.documentElement.lang = languageOf(settings);
  if (title !== undefined && title !== '') {
    doc.title = title;
  }
}
