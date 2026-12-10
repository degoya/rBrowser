import { afterEach, describe, expect, it, vi } from 'vitest';
import { defineComponent, h, nextTick } from 'vue';
import '../../panel/texts.js';
import { usePanel } from './mount';
import { flattenTexts, fromPanelsWindow, mountPanelForTest, panelStrings } from './testing';

const Demo = defineComponent({
  setup() {
    const panel = usePanel();
    const run = (): void => void panel.call({ tool: 'run' }, { a: 1 }).catch(() => undefined);
    return () => h('button', { id: 'run', onClick: run, textContent: panel.t('panel.run') });
  },
});

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = '';
});

describe('a panel mounted for a test (RB-100-45)', () => {
  it('flattens a locale file to full keys', () => {
    expect(flattenTexts({ panel: { title: 'T', tabs: { a: 'A' } }, name: 'N' })).toEqual({ 'panel.title': 'T', 'panel.tabs.a': 'A', name: 'N' });
    expect(flattenTexts({}, '')).toEqual({});
  });

  it('gives a plugin its texts and the host failures', () => {
    const strings = panelStrings('hello-panel');
    expect(Object.keys(strings).some((key) => key.startsWith('plugin.hello-panel.'))).toBe(true);
    expect(strings['plugins.error.busy']).toBeTypeOf('string');
    expect(Object.keys(strings).some((key) => key.startsWith('settings.'))).toBe(false);
  });

  it('records the posts and answers the newest call', async () => {
    const mounted = mountPanelForTest(Demo, { prefix: 'plugin.demo.', name: 'demo panel' });
    expect(mounted.posted[0]).toEqual({ type: 'settings' });
    fromPanelsWindow({ type: 'settings', strings: { 'plugin.demo.panel.run': 'Run' }, settings: {} });
    await nextTick();
    expect(document.querySelector('#run')?.textContent).toBe('Run');
    (document.querySelector('#run') as HTMLButtonElement).click();
    expect(mounted.posted.filter((m) => m.type === 'call')).toEqual([{ type: 'call', id: 1, tool: 'run', args: { a: 1 } }]);
    expect(() => mounted.answer('other', 1)).toThrow('no call to other');
    mounted.answer('run', 'done');
    mounted.unmount();
    expect(document.querySelector('#run')).toBeNull();
  });

  it('clones each post when asked, as the frame does', () => {
    const posted: Record<string, unknown>[] = [];
    const mounted = mountPanelForTest(Demo, { prefix: 'plugin.demo.', name: 'demo panel', clone: true, posted });
    expect(mounted.posted).toBe(posted);
    expect(posted[0]).toEqual({ type: 'settings' });
    mounted.unmount();
  });
});
