// RB-099-28 (docs/roadmap/jobs/acceptance/099-28-screenshot-lazy-bilder.md): a full-page shot of
// tests/fixtures/lazy-images/ (20 `loading="lazy"` images and 4 an IntersectionObserver loads,
// all below the fold) in every view of the agent project. Measured: one PNG per view,
// `imagesPending` false in each - the pre-pass scrolled every image in before its deadline - and
// each PNG reaching the page's end (RB-099-41): its height in CSS px within 2 % of the page's
// height at the breakpoint's height (`pageHeight` of the answer), so a viewport stretched to the
// page (a 150vh hero thousands of px tall) or a cut image fails. That the PNG shows all 24 images
// (and "loaded: 24 of 24" at its end) is the agent's look at the copied PNGs; the owner
// countersigns it.

import { outcome } from '../../lib/case.ts';
import { fullPageShots, loadEverywhere, pageEndMeasurements, shotMeasurements, viewWidths } from '../steps.ts';
import type { Scenario } from '../scenario.ts';

export const rb09928: Scenario = {
  id: 'RB-099-28',
  title: 'Full page with lazy images',
  covers: [
    'a page with 20 lazy images below the viewport, captured whole: the shot shows all 20 (plus the 4 observed)',
    'the answer of every view says imagesPending: false',
    'RB-099-41: every PNG reaches the page end, its CSS height within 2 % of pageHeight at the breakpoint height',
  ],
  ownerBoxes: [
    'the PNGs show all 24 images and "loaded: 24 of 24" at the end (countersign the agent\'s look)',
    'RB-099-41: the hero is 1.5 viewport heights tall in every PNG (countersign the agent\'s look)',
  ],
  async run(ctx) {
    await loadEverywhere(ctx, `${ctx.origin}/lazy-images/index.html`);
    const widths = await viewWidths(ctx);
    const { shots, files } = await fullPageShots(ctx, 'lazy');
    return {
      ...outcome([...shotMeasurements(shots), ...pageEndMeasurements(shots, widths)], [
        `look at ${files.filter((file) => file.endsWith('.png')).join(', ') || 'the PNGs (none copied)'}: 24 images, "loaded: 24 of 24" at the end, the hero 1.5 viewports tall`,
      ]),
      files,
    };
  },
};
