// What a modal layer hides is out of reach (RB-090-08, WCAG 4.1.2): Reka's modal dialogs, selects
// and menus hide everything beside them from assistive technology with `aria-hidden`, marked
// `data-aria-hidden` (the `aria-hidden` package's `hideOthers`), but leave it focusable - axe's
// `aria-hidden-focus`. Each element so marked is inert as well while the mark stands and a modal
// layer is open, so neither Tab nor a pointer reaches it; an `inert` the page set itself is never
// lifted. A modal layer is told by the body's `pointer-events: none`, which Reka's modal layers
// set and its combobox (UInputMenu) does not: a combobox marks the page too, but Tab and a click
// must still leave it. The shell's pages and the panels take it from their mount
// (`ui/src/bootstrap.ts`, `mount.ts`).

const MARK = 'data-aria-hidden';
const OURS = 'data-rb-inert';

function follow(el: Element, modal: boolean): void {
  if (modal && el.hasAttribute(MARK)) {
    if (!el.hasAttribute('inert')) {
      el.setAttribute('inert', '');
      el.setAttribute(OURS, '');
    }
  } else if (el.hasAttribute(OURS)) {
    el.removeAttribute('inert');
    el.removeAttribute(OURS);
  }
}

function sync(doc: Document): void {
  const modal = doc.body.style.pointerEvents === 'none';
  for (const el of doc.body.querySelectorAll(`[${MARK}], [${OURS}]`)) follow(el, modal);
}

/** Keeps every element of `doc` that a modal layer hid inert while it is hidden; returns the stop. */
export function inertBehindModals(doc: Document): () => void {
  const observer = new MutationObserver(() => sync(doc));
  observer.observe(doc.body, { subtree: true, attributes: true, attributeFilter: [MARK, 'style'] });
  sync(doc);
  return () => observer.disconnect();
}
