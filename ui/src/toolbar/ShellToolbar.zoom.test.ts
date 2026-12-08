// The toolbar at 200 % text (RB-090-08, WCAG 1.4.4): Windows' text size grows the shell through
// its root font size (RB-090-26), so every rem-sized box doubles while the window keeps its
// pixels. Nothing is cut off - the row with the address bar at its floor fits the window - and
// every control that left the row is in the overflow menu by its name. The widths are
// `test/toolbarLayout.ts`'s, grown by the text size.
import { describe, expect, it } from 'vitest';
import { menuLabels, rowWidth, setup, states, useTextScale, useToolbarLayout } from '../test/toolbarLayout';
import { fitMetrics } from './fit';

useToolbarLayout();

describe('the toolbar at 200 % text', () => {
  it.each([2560, 1920, 1366, 1024, 800])('at %i px: nothing is cut off and what left the row is in the menu', async (width) => {
    useTextScale(200);
    const { wrapper } = await setup(width);
    expect(rowWidth(wrapper)).toBeLessThanOrEqual(width);
    const form = wrapper.get('form');
    expect(form.element.closest('[data-state="hidden"]')).toBeNull();
    expect(wrapper.get('input[type="text"]').attributes('disabled')).toBeUndefined();
    const now = states(wrapper);
    expect(now.navigation).toBe('shown');
    expect(wrapper.find('[data-testid="toolbar-overflow"]').exists(), 'the main menu stays').toBe(true);
    const labels = await menuLabels(wrapper);
    for (const id of Object.keys(now).filter((group) => now[group] === 'hidden' && group !== 'logo')) {
      for (const button of wrapper.get(`[data-toolbar-group="${id}"]`).findAll('button')) {
        const name = button.attributes('aria-label') ?? '';
        expect(labels.some((label) => label.includes(name)), `${id}: ${name}`).toBe(true);
      }
    }
  });

  it('measures the row in rem: its floor, gaps and padding double', async () => {
    useTextScale(200);
    expect(fitMetrics(2)).toEqual({ addressMin: 480, gap: 16, padding: 32, iconWidth: 64 });
    const { wrapper } = await setup(1024);
    const hidden = Object.values(states(wrapper)).filter((state) => state === 'hidden').length;
    wrapper.unmount();
    useTextScale(100);
    const { wrapper: normal } = await setup(1024);
    expect(Object.values(states(normal)).filter((state) => state === 'hidden').length).toBeLessThan(hidden);
  });
});
