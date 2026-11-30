import { describe, expect, it } from 'vitest';
import { guardZoom as panelGuard } from '../../plugins/web-common/panel-ui/src/zoomGuard';
import { guardZoom } from './zoomGuard';

// RB-080-50, RB-099-34: the shell's pages and the plugin panels take the page-zoom gestures with
// one guard (its tests are the panel runtime's, `zoomGuard.test.ts` there): no second key list.
describe('the zoom guard of the shell pages', () => {
  it('is the panel runtime guard', () => {
    expect(guardZoom).toBe(panelGuard);
  });
});
