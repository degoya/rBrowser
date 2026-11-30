// The show of what `fixed_hide.js` hid (RB-099-41, `fixed_script.rs`): after the last section of a
// full page - also after a failed or dropped shot - and before the first (a list an earlier
// capture left). Every element kept in the world's global `key` gets back its own inline values
// of `visibility` and the transition properties (removed where it had none; a `style` attribute
// that was not there before goes again when nothing is left in it), and the list is forgotten.
// It answers `{ shown }`, the elements put back.
(key) => {
  const kept = globalThis[key];
  delete globalThis[key];
  let shown = 0;
  if (!(kept instanceof Map)) return { shown };
  for (const [element, saved] of kept) {
    const style = element.style;
    for (const [name, value, priority] of saved.props) {
      if (value) style.setProperty(name, value, priority);
      else style.removeProperty(name);
    }
    if (saved.bare && style.length === 0) element.removeAttribute('style');
    shown += 1;
  }
  return { shown };
}
