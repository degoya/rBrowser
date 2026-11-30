import { describe, expect, it } from 'vitest';
import { applyDocument, languageOf } from './document';

describe('the panel document (RB-110-19)', () => {
  it('reads ui.language as a language tag, English for anything else', () => {
    expect(languageOf({ 'ui.language': 'de' })).toBe('de');
    expect(languageOf({ 'ui.language': 'en-XA' })).toBe('en-XA');
    expect(languageOf({ 'ui.language': '"><b>' })).toBe('en');
    expect(languageOf({ 'ui.language': 3 })).toBe('en');
    expect(languageOf(undefined)).toBe('en');
  });

  it('sets <html lang> and, given one, the title', () => {
    const doc = document.implementation.createHTMLDocument();
    doc.title = 'Hello panel';
    applyDocument(doc, { 'ui.language': 'fr' });
    expect(doc.documentElement.lang).toBe('fr');
    expect(doc.title).toBe('Hello panel');
    applyDocument(doc, {}, 'Bonjour');
    expect(doc.documentElement.lang).toBe('en');
    expect(doc.title).toBe('Bonjour');
  });
});
