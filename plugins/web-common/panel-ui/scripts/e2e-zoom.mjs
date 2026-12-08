// The 200 % text check of e2e.mjs (RB-090-08, WCAG 1.4.4), run inside a panel's frame: every
// control that is drawn - not hidden, inert, disabled or a visually hidden 1 px stand-in - is
// scrolled into sight, and the element at its middle must be the control itself (or what it
// holds, or the label that operates it). A control clipped by its box or covered by another is
// named. The function is serialised into the frame: it may use nothing from outside.

export function cutOffControls() {
  const CONTROLS = 'button, a[href], input:not([type="hidden"]), select, textarea, summary, [role="button"], [role="link"], [role="checkbox"], [role="radio"], [role="switch"], [role="tab"], [role="menuitem"], [role="option"], [role="slider"], [role="combobox"]';
  const name = (el) => `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ''} "${(el.getAttribute('aria-label') ?? el.textContent ?? '').trim().slice(0, 40)}"`;
  const cut = [];
  for (const el of document.querySelectorAll(CONTROLS)) {
    if (el.closest('[hidden], [inert], [aria-hidden="true"]') !== null || el.disabled === true) continue;
    const style = getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden') continue;
    let box = el.getBoundingClientRect();
    if (box.width <= 1 || box.height <= 1) continue;
    el.scrollIntoView({ block: 'center', inline: 'center' });
    box = el.getBoundingClientRect();
    const x = box.left + box.width / 2;
    const y = box.top + box.height / 2;
    const hit = x >= 0 && y >= 0 && x < innerWidth && y < innerHeight ? document.elementFromPoint(x, y) : null;
    const label = hit?.closest('label');
    const reached = hit !== null && (el === hit || el.contains(hit) || (label !== null && label !== undefined && label.contains(el)) || (label?.control ?? null) === el);
    if (!reached) cut.push(`${name(el)} under ${hit === null ? 'nothing (outside the frame)' : name(hit)}`);
  }
  return cut;
}
