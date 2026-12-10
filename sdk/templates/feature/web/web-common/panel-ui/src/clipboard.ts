// Copying text from a panel (RB-100-45): the async clipboard where the sandboxed frame may reach
// it, else the old `execCommand('copy')` on a hidden field - the one implementation every panel
// takes (the page scripts keep their own, they run outside the panel runtime).

/** Writes `text` to the clipboard; false when neither way copies (the caller says so, or leaves
 * the text on screen to select). */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    // `select()` focuses the hidden field; focus goes back where it was once it is gone.
    const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const field = document.createElement('textarea');
    field.value = text;
    field.setAttribute('readonly', '');
    field.style.position = 'fixed';
    field.style.opacity = '0';
    document.body.append(field);
    field.select();
    try {
      return document.execCommand('copy');
    } catch {
      return false;
    } finally {
      field.remove();
      focused?.focus();
    }
  }
}
