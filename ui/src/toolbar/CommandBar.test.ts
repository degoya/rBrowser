// The one frame of the bars over the toolbar strip (RB-100-48): the strip's place and look, the
// element it is, and Escape as one event.
import { afterEach, describe, expect, it } from 'vitest';
import { mount, type VueWrapper } from '@vue/test-utils';
import { h } from 'vue';
import CommandBar from './CommandBar.vue';

let current: VueWrapper | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
});

function escape(target: Element): KeyboardEvent {
  const event = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  target.dispatchEvent(event);
  return event;
}

describe('CommandBar', () => {
  it('covers the toolbar strip as a div and passes its attributes on', () => {
    current = mount(CommandBar, {
      attrs: { role: 'dialog', 'aria-label': 'Bar', 'data-testid': 'bar' },
      slots: { default: () => h('button', 'inside') },
      attachTo: document.body,
    });
    const bar = current.get('[data-testid="bar"]');
    expect(bar.element.tagName).toBe('DIV');
    expect(bar.attributes('role')).toBe('dialog');
    expect(bar.attributes('aria-label')).toBe('Bar');
    for (const name of ['fixed', 'inset-x-0', 'top-0', 'z-50', 'flex', 'h-11', 'overflow-x-auto', 'bg-elevated']) {
      expect(bar.classes()).toContain(name);
    }
    expect(bar.find('button').text()).toBe('inside');
  });

  it('is a form when asked and keeps its own listeners', async () => {
    let submitted = 0;
    current = mount(CommandBar, {
      props: { as: 'form' },
      attrs: { 'data-testid': 'bar', onSubmit: (event: Event) => (event.preventDefault(), (submitted += 1)) },
      attachTo: document.body,
    });
    const bar = current.get('[data-testid="bar"]');
    expect(bar.element.tagName).toBe('FORM');
    await bar.trigger('submit');
    expect(submitted).toBe(1);
  });

  it('turns Escape inside it into one escape event and keeps it from the page', () => {
    current = mount(CommandBar, {
      slots: { default: () => h('input', { 'data-testid': 'field' }) },
      attachTo: document.body,
    });
    const event = escape(current.get('[data-testid="field"]').element);
    expect(current.emitted('escape')).toHaveLength(1);
    expect(event.defaultPrevented).toBe(true);
  });

  it('as a passive bar takes no clicks and hears no Escape', () => {
    current = mount(CommandBar, { props: { passive: true }, attrs: { 'data-testid': 'bar' }, attachTo: document.body });
    const bar = current.get('[data-testid="bar"]');
    expect(bar.classes()).toContain('pointer-events-none');
    expect(bar.classes()).toContain('overflow-hidden');
    expect(bar.classes()).not.toContain('overflow-x-auto');
    const event = escape(bar.element);
    expect(current.emitted('escape')).toBeUndefined();
    expect(event.defaultPrevented).toBe(false);
  });

  it('exposes its element for the bar that focuses or contains in it', () => {
    current = mount(CommandBar, { attrs: { 'data-testid': 'bar' }, attachTo: document.body });
    const exposed = (current.vm as unknown as { el: HTMLElement | null }).el;
    expect(exposed).toBe(current.get('[data-testid="bar"]').element);
  });
});
