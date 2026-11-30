// The hide of a full page's fixed and stuck sticky elements (RB-099-41, `fixed_script.rs`),
// evaluated in an isolated world after each section's scroll from the second on. It walks the
// document and its open shadow roots (at most `max` elements) and finds the elements that stay
// in view whatever the scroll: `position: fixed`, and `position: sticky` while stuck - its box
// lies elsewhere than with `position: static` (its place in the flow, a sticky sidebar or table
// head further down is not stuck there and stays). Each one found is hidden with
// `visibility: hidden` and `transition: none`, both `!important` in its inline style, after its
// own inline values of those properties are kept in the world's global `key`; one kept that is
// no longer found (a sticky element back in its place) gets them back. Only those properties are
// touched: what the page sets inline meanwhile (a header's transform) stays. A list an earlier
// capture left is taken over, never a reason to skip. It answers `{ hidden }`, the elements hidden.
(key, max) => {
  const props = [
    'visibility',
    'transition-property',
    'transition-duration',
    'transition-timing-function',
    'transition-delay',
    'transition-behavior',
  ];
  const kept = globalThis[key] instanceof Map ? globalThis[key] : (globalThis[key] = new Map());
  const restore = (element, saved) => {
    const style = element.style;
    for (const [name, value, priority] of saved.props) {
      if (value) style.setProperty(name, value, priority);
      else style.removeProperty(name);
    }
    if (saved.bare && style.length === 0) element.removeAttribute('style');
  };
  const stuck = (element, style) => {
    const before = element.getBoundingClientRect();
    const bare = element.getAttribute('style') === null;
    const value = style.getPropertyValue('position');
    const priority = style.getPropertyPriority('position');
    style.setProperty('position', 'static', 'important');
    const flow = element.getBoundingClientRect();
    if (value) style.setProperty('position', value, priority);
    else style.removeProperty('position');
    if (bare && style.length === 0) element.removeAttribute('style');
    return Math.abs(before.top - flow.top) > 0.5 || Math.abs(before.left - flow.left) > 0.5;
  };
  const all = [];
  const roots = [document];
  while (roots.length > 0 && all.length < max) {
    const root = roots.pop();
    for (const element of root.querySelectorAll('*')) {
      if (all.length >= max) break;
      all.push(element);
      if (element.shadowRoot) roots.push(element.shadowRoot);
    }
  }
  const found = new Set();
  for (const element of all) {
    const style = element.style;
    if (!style) continue;
    const position = getComputedStyle(element).position;
    if (position === 'fixed' || (position === 'sticky' && stuck(element, style))) found.add(element);
  }
  for (const [element, saved] of kept) {
    if (found.has(element)) continue;
    restore(element, saved);
    kept.delete(element);
  }
  for (const element of found) {
    if (kept.has(element)) continue;
    const style = element.style;
    kept.set(element, {
      bare: element.getAttribute('style') === null,
      props: props.map((name) => [name, style.getPropertyValue(name), style.getPropertyPriority(name)]),
    });
    style.setProperty('transition', 'none', 'important');
    style.setProperty('visibility', 'hidden', 'important');
  }
  return { hidden: kept.size };
}
