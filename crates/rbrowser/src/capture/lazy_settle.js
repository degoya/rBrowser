// The settle script of a full-page capture's pre-pass (RB-099-28, RB-099-31, `lazy_script.rs`),
// evaluated in an isolated world after the walk's way back. Within `ms` it
//
// 1. waits for the page to go quiet: no style, class or child change for `quietMs` (a scroll
//    handler that shows again what came back into view, a script's tween), at most `maxQuietMs`;
// 2. puts every finite animation of the document timeline that has not ended at its final look,
//    a millisecond before its end, as the capture's freeze does (`rb_visual::prepare`): a reveal
//    run again on the way back, or one the freeze holds at its start, would show nothing;
// 3. waits for what is still loading across the viewport's width: the images (`complete` is
//    false while a `<picture>` or `srcset` source chosen anew loads) and the CSS background
//    images of the elements (one set by a script as well), each until decoded - a broken one
//    counts as done.
//
// It answers `{ pending }`: how many were still loading when the time ran out.
async (ms, quietMs, maxQuietMs, maxElements, maxBackgrounds) => {
  const start = performance.now();
  const left = () => Math.max(0, ms - (performance.now() - start));
  const sleep = (wait) => new Promise((done) => setTimeout(done, wait));

  const cap = Math.min(maxQuietMs, ms);
  if (cap > 0 && typeof MutationObserver === 'function' && document.documentElement) {
    await new Promise((done) => {
      let last = performance.now();
      const observer = new MutationObserver(() => {
        last = performance.now();
      });
      observer.observe(document.documentElement, {
        subtree: true,
        childList: true,
        attributes: true,
        attributeFilter: ['style', 'class'],
      });
      const check = () => {
        const now = performance.now();
        if (now - last >= quietMs || now - start >= cap) {
          observer.disconnect();
          done();
          return;
        }
        setTimeout(check, Math.min(quietMs, 50));
      };
      setTimeout(check, Math.min(quietMs, cap));
    });
  }

  if (typeof document.getAnimations === 'function') {
    for (const animation of document.getAnimations()) {
      if (animation.timeline !== document.timeline || animation.playbackRate <= 0) {
        continue;
      }
      if (animation.playState === 'finished' || animation.playState === 'idle') {
        continue;
      }
      const timing =
        animation.effect && typeof animation.effect.getComputedTiming === 'function'
          ? animation.effect.getComputedTiming()
          : null;
      const end = timing ? Number(timing.endTime) : Infinity;
      if (!Number.isFinite(end) || end <= 1 || Number(animation.currentTime) >= end - 1) {
        continue;
      }
      try {
        animation.currentTime = end - 1;
      } catch (error) {
        // An animation that refuses a time stays as it is.
      }
    }
  }

  const width = window.innerWidth;
  const across = (element) => {
    const box = element.getBoundingClientRect();
    return box.width > 0 && box.height > 0 && box.right > 0 && box.left < width;
  };
  const images = Array.from(document.images).filter((img) => !img.complete && across(img));
  const waits = images.map((img) => img.decode().catch(() => undefined));
  const urls = new Set();
  const elements = document.getElementsByTagName('*');
  const count = Math.min(elements.length, maxElements);
  for (let i = 0; i < count && urls.size < maxBackgrounds; i += 1) {
    const element = elements[i];
    const background = getComputedStyle(element).backgroundImage;
    if (!background || background.indexOf('url(') < 0 || !across(element)) {
      continue;
    }
    for (const match of background.matchAll(/url\(\s*(['"]?)(.*?)\1\s*\)/g)) {
      if (match[2] && !match[2].startsWith('data:') && urls.size < maxBackgrounds) {
        urls.add(match[2]);
      }
    }
  }
  const probes = Array.from(urls).map((url) => {
    const probe = new Image();
    probe.src = url;
    return probe;
  });
  waits.push(...probes.map((probe) => probe.decode().catch(() => undefined)));
  if (waits.length === 0) {
    return { pending: 0 };
  }
  const late = await Promise.race([
    Promise.all(waits).then(() => false),
    sleep(left()).then(() => true),
  ]);
  if (!late) {
    return { pending: 0 };
  }
  const still = (img) => !img.complete;
  return { pending: images.filter(still).length + probes.filter(still).length };
}
