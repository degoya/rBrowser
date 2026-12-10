// A short CSS selector for an element, for reports, logs and the highlight, one for every
// TypeScript bundle (RB-100-55): an id when it is unique, else the element's tag, up to two
// classes and its position among its siblings of the same tag, joined upwards with `>` until the
// selector matches the element alone. The element's full path from the root, which a finding's
// stable id is made of, is `elementPath` (element-path.ts). The page scripts injected unbundled
// (form-autofill's src/page.js and src/target.js, color-picker's page/picker.js) cannot import
// this and carry selectors of their own.

/** The longest selector a report keeps (overlays' src/report.rs `MAX_SELECTOR_CHARS`). */
export const MAX_SELECTOR_CHARS = 300;
const MAX_DEPTH = 6;

function escape(text: string): string {
  if (typeof CSS !== 'undefined' && typeof CSS.escape === 'function') return CSS.escape(text);
  return text.replace(/[^a-zA-Z0-9_-]/g, (char) => `\\${char}`);
}

function unique(root: ParentNode, selector: string, element: Element): boolean {
  try {
    const found = root.querySelectorAll(selector);
    return found.length === 1 && found[0] === element;
  } catch {
    return false;
  }
}

function matches(element: Element, selector: string): boolean {
  try {
    return element.matches(selector);
  } catch {
    return false;
  }
}

/** The element's siblings with itself: its parent's children, a shadow root's at the top of one. */
function siblings(element: Element): Element[] {
  const parent = element.parentNode;
  return parent && 'children' in parent ? Array.from((parent as ParentNode).children) : [element];
}

function place(element: Element): number {
  const same = siblings(element).filter((child) => child.localName === element.localName);
  return same.indexOf(element) + 1;
}

function step(element: Element): string {
  let part = element.localName;
  part += Array.from(element.classList)
    .slice(0, 2)
    .map((name) => `.${escape(name)}`)
    .join('');
  if (siblings(element).some((child) => child !== element && matches(child, part))) {
    part += `:nth-of-type(${place(element)})`;
  }
  return part;
}

/** A selector for `element` within its tree (the document, or the shadow root it is in), at most
 *  {@link MAX_SELECTOR_CHARS} characters. */
export function cssPath(element: Element): string {
  const root = element.getRootNode();
  // A shadow root is a document fragment; anything else is searched from the document.
  const scope: ParentNode = root.nodeType === 11 ? (root as ShadowRoot) : element.ownerDocument;
  const parts: string[] = [];
  let node: Element | null = element;
  while (node && parts.length < MAX_DEPTH) {
    if (node.id && unique(scope, `#${escape(node.id)}`, node)) {
      parts.unshift(`#${escape(node.id)}`);
      break;
    }
    parts.unshift(step(node));
    if (unique(scope, parts.join(' > '), element) || node.localName === 'body' || node.localName === 'html') break;
    node = node.parentElement;
  }
  return parts.join(' > ').slice(0, MAX_SELECTOR_CHARS);
}
