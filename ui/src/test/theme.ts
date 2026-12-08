// Both themes for the accessibility tests (RB-090-08): the document's root carries the theme as
// the shell's pages do (`theme/theme.ts`), and a shell made for the test resolves "system" to it.

import { applyTheme, type ResolvedTheme } from '../theme/theme';

/** The themes every surface is checked in. */
export const THEMES: readonly ResolvedTheme[] = ['dark', 'light'];

/** A system colour-scheme query that answers `theme`, for `createShell`'s environment. */
export function systemQuery(theme: ResolvedTheme) {
  return () => ({ matches: theme === 'dark', addEventListener: () => undefined, removeEventListener: () => undefined });
}

/** The shell's environment for a page in `theme`: the document's own root. */
export function themedEnv(theme: ResolvedTheme) {
  return { root: document.documentElement, matchMedia: systemQuery(theme) };
}

/** Puts the document in `theme` (for pages that make no shell of their own). */
export function useTheme(theme: ResolvedTheme): void {
  applyTheme(document.documentElement, theme);
}

/** The document as a test found it: no theme class, no colour scheme. */
export function clearTheme(): void {
  document.documentElement.classList.remove('dark');
  document.documentElement.style.colorScheme = '';
}
