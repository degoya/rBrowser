// The Lighthouse panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility
// test (src/a11y/panelA11y.ts): the sidecar ready, one finished run at one breakpoint.
export default {
  title: 'Lighthouse',
  tooltip: '#cancel',
  answer: (call) =>
    call.tool === 'status'
      ? {
          sidecar: { available: true, running: null, queued: 0 },
          latest: {
            runId: 'r1',
            url: 'https://example.test/',
            categories: ['performance', 'seo'],
            breakpoints: [
              { breakpoint: 'mobile', view: 1, width: 375, height: 812, formFactor: 'mobile', url: 'https://example.test/', scores: { performance: 48, seo: 92 }, report: '.rbrowser/out/lighthouse/r1/mobile.html', json: '', findings: 2 },
            ],
            previous: null,
          },
        }
      : {},
};
