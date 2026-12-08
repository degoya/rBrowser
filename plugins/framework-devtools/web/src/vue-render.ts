// What the Vue panel draws (RB-080-24, RB-080-31): the tab strip, the rows of the tree pane
// (components, a custom inspector's nodes, routes or timeline events) and the sections and rows
// of the state pane. Plain DOM, replaced on every render; the controller (`vue-controller.ts`)
// decides what the rows are.

import type { Row, StateRow } from './vue-model';

/** A tab of the panel. */
export interface Tab {
  id: string;
  label: string;
}

/** What the tree pane's rows do. */
export interface TreeHandlers {
  selected: string | null;
  /** Shown instead of rows when there are none. */
  emptyText: string;
  /** The row's log type (`warning`, `error`) for the timeline's colours, when it has one. */
  logType?: (id: string) => string | undefined;
  onToggle(id: string): void;
  onSelect(id: string): void;
  onHover?: (id: string) => void;
  onOpen?: (id: string) => void;
}

/** The tab strip: a button per tab, the active one selected. */
export function renderTabs(nav: HTMLElement, tabs: readonly Tab[], active: string, onSelect: (id: string) => void): void {
  nav.replaceChildren();
  for (const tab of tabs) {
    const button = document.createElement('button');
    button.type = 'button';
    button.setAttribute('role', 'tab');
    button.setAttribute('aria-selected', String(tab.id === active));
    button.dataset.tab = tab.id;
    button.textContent = tab.label;
    button.addEventListener('click', () => onSelect(tab.id));
    nav.append(button);
  }
}

/** Moves the tree's one Tab stop to `item` (RB-090-08: the tree is a single stop, arrows inside). */
function rove(list: HTMLElement, item: HTMLElement): void {
  for (const other of list.querySelectorAll<HTMLElement>('li[role="treeitem"]')) other.tabIndex = other === item ? 0 : -1;
}

/** The row a key moves the focus to from `item`, if the key moves it. */
function target(list: HTMLElement, item: HTMLElement, key: string): HTMLElement | undefined {
  const items = [...list.querySelectorAll<HTMLElement>('li[role="treeitem"]')];
  const at = items.indexOf(item);
  if (key === 'ArrowDown') return items[at + 1];
  if (key === 'ArrowUp') return items[at - 1];
  if (key === 'Home') return items[0];
  if (key === 'End') return items[items.length - 1];
  return undefined;
}

/** The row above `item` one level up: its parent, if it has one. */
function parentOf(list: HTMLElement, item: HTMLElement): HTMLElement | undefined {
  const items = [...list.querySelectorAll<HTMLElement>('li[role="treeitem"]')];
  const level = Number(item.getAttribute('aria-level'));
  return items
    .slice(0, items.indexOf(item))
    .reverse()
    .find((other) => Number(other.getAttribute('aria-level')) < level);
}

/**
 * The keys of a row (the WAI-ARIA tree): arrows and Home/End move; Right opens a closed row and
 * moves into an open one, Left closes an open row and moves to the parent from any other; Enter
 * and Space select.
 */
function onKey(list: HTMLElement, item: HTMLElement, row: Row, handlers: TreeHandlers, event: KeyboardEvent): void {
  const next = target(list, item, event.key);
  if (next !== undefined) next.focus();
  else if (event.key === 'ArrowRight' && row.hasChildren && !row.expanded) handlers.onToggle(row.id);
  else if (event.key === 'ArrowRight' && row.hasChildren) target(list, item, 'ArrowDown')?.focus();
  else if (event.key === 'ArrowLeft' && row.hasChildren && row.expanded) handlers.onToggle(row.id);
  else if (event.key === 'ArrowLeft') parentOf(list, item)?.focus();
  else if (event.key === 'Enter' || event.key === ' ') handlers.onSelect(row.id);
  else if (!['ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
  event.preventDefault();
}

/**
 * The tree pane's rows: a toggle for a node with children, the label, the tags. The rows are one
 * Tab stop that the arrow keys walk; a render keeps the focus on the row that had it.
 */
export function renderTreeList(list: HTMLElement, shown: readonly Row[], handlers: TreeHandlers): void {
  const active = list.ownerDocument.activeElement;
  const focused = active instanceof HTMLElement && list.contains(active) ? active.dataset.id : undefined;
  list.replaceChildren();
  if (shown.length === 0) {
    const empty = document.createElement('li');
    empty.className = 'empty';
    empty.textContent = handlers.emptyText;
    list.append(empty);
    return;
  }
  for (const row of shown) {
    const item = document.createElement('li');
    item.setAttribute('role', 'treeitem');
    item.dataset.id = row.id;
    item.setAttribute('aria-level', String(row.depth + 1));
    item.style.paddingLeft = `${row.depth * 14 + 4}px`;
    if (row.hasChildren) item.setAttribute('aria-expanded', String(row.expanded));
    if (row.id === handlers.selected) item.setAttribute('aria-selected', 'true');
    const log = handlers.logType?.(row.id);
    if (log !== undefined && log !== 'default') item.dataset.log = log;
    item.tabIndex = -1;
    // The mouse's toggle; the row says whether it is open (aria-expanded) and the arrows open it.
    const toggle = document.createElement('span');
    toggle.className = 'toggle';
    toggle.setAttribute('aria-hidden', 'true');
    toggle.textContent = row.hasChildren ? (row.expanded ? '▾' : '▸') : '';
    toggle.addEventListener('click', (event) => {
      event.stopPropagation();
      handlers.onToggle(row.id);
    });
    const label = document.createElement('span');
    label.className = 'label';
    label.textContent = row.label;
    item.append(toggle, label);
    for (const tag of row.tags) {
      const badge = document.createElement('span');
      badge.className = 'tag';
      badge.textContent = tag;
      item.append(badge);
    }
    item.addEventListener('click', () => handlers.onSelect(row.id));
    item.addEventListener('keydown', (event) => onKey(list, item, row, handlers, event));
    item.addEventListener('focus', () => rove(list, item));
    if (handlers.onHover) {
      const hover = handlers.onHover;
      item.addEventListener('mouseenter', () => hover(row.id));
    }
    if (handlers.onOpen) {
      const open = handlers.onOpen;
      item.addEventListener('dblclick', () => open(row.id));
    }
    list.append(item);
  }
  const items = [...list.querySelectorAll<HTMLElement>('li[role="treeitem"]')];
  const keep = items.find((item) => item.dataset.id === focused);
  const stop = keep ?? items.find((item) => item.dataset.id === handlers.selected) ?? items[0];
  if (stop !== undefined) rove(list, stop);
  keep?.focus();
}

/** The state pane: a heading per section (named by `sectionText`), a row per entry. */
export function renderStateTable(
  table: HTMLElement,
  entries: readonly StateRow[],
  emptyText: string,
  sectionText: (section: string) => string = (section) => section,
): void {
  table.replaceChildren();
  if (entries.length === 0) {
    const line = document.createElement('p');
    line.className = 'empty';
    line.textContent = emptyText;
    table.append(line);
    return;
  }
  let section = '';
  for (const entry of entries) {
    if (entry.section !== section) {
      section = entry.section;
      const heading = document.createElement('h3');
      heading.textContent = sectionText(section);
      table.append(heading);
    }
    const row = document.createElement('div');
    row.className = 'row';
    const key = document.createElement('span');
    key.className = 'key';
    key.textContent = entry.key;
    const value = document.createElement('span');
    value.className = 'value';
    value.textContent = entry.value;
    row.append(key, value);
    table.append(row);
  }
}
