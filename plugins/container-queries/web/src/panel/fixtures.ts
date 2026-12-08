// The container-queries panel's analysis as the tool `analyze` answers it (RB-094-01 panel tests,
// RB-090-08 accessibility test): two named containers in two views, one resized across a
// boundary, a size container without a name.

const card = (inline: number, matching: number[], resized: boolean, view: number, label: string) => ({
  view,
  label,
  breakpoint: label.toLowerCase(),
  inline: { size: inline, below: inline >= 500 ? 500 : 300, above: inline >= 500 ? null : 500 },
  block: { size: 300, below: null, above: null },
  matching,
  resized,
});

export const ANALYSIS = {
  conditions: [
    { name: 'card', query: '(min-width: 500px)', supported: true, bounds: [{ axis: 'inline', op: '>=', value: '500px', px: 500 }] },
    { name: 'card', query: '(max-width: 300px)', supported: true, bounds: [{ axis: 'inline', op: '<=', value: '300px', px: 300 }] },
    {
      name: 'shell',
      query: '(400px <= width < 900px)',
      supported: true,
      bounds: [
        { axis: 'inline', op: '>=', value: '400px', px: 400 },
        { axis: 'inline', op: '<', value: '900px', px: 900 },
      ],
    },
    { name: '', query: '(min-height: 200px)', supported: true, bounds: [{ axis: 'block', op: '>=', value: '200px', px: 200 }] },
  ],
  containers: [
    { path: 'html > body > main', selector: 'main.shell', names: ['shell'], type: 'inline-size', conditions: [2], views: [], switches: [] },
    {
      path: 'html > body > main > article',
      selector: 'article#hero',
      names: ['card'],
      type: 'inline-size',
      conditions: [0, 1],
      views: [card(280, [1], false, 1, 'Phone'), card(400, [], true, 2, 'Desktop')],
      switches: [{ from: 1, to: 2, gained: [], lost: [1] }],
    },
    { path: 'aside', selector: 'aside.side', names: [], type: 'size', conditions: [3], views: [], switches: [] },
  ],
  views: [
    { view: 1, label: 'Phone', breakpoint: 'phone', width: 375, containers: 3, unreadableSheets: 0, truncated: false },
    { view: 2, label: 'Desktop', breakpoint: 'desktop', width: 1280, containers: 3, unreadableSheets: 1, truncated: false },
  ],
  overlay: true,
};
