// RB-099-29 (docs/roadmap/jobs/acceptance/099-29-video-codec-hinweis.md): an MP4 (H.264) page
// brings one notice that names the codec and that WebM plays; a WebM page brings none. Over MCP
// the notice is the status bar's message (`status_messages`): the MP4 page in every view gives
// exactly one new message about it; then the WebM page, and after it a second MP4 page as the
// barrier - its notice arrives after any the WebM page would have caused, so none between the
// two means none came. The finding in the findings panel is a look at the window: the owner's.

import { measure, outcome } from '../../lib/case.ts';
import { waitFor } from '../../lib/measure.ts';
import { writeJson } from '../evidence.ts';
import { loadEverywhere } from '../steps.ts';
import type { AcceptanceContext, Scenario } from '../scenario.ts';

const NOTICE_TIMEOUT_MS = 30_000;

export interface Message {
  id?: number | string;
  level?: string;
  messageKey?: string;
  text?: string;
}

/** The messages of a `status_messages` answer: a list, or `{messages: [...]}`. */
export function messagesOf(value: unknown): Message[] {
  const list = Array.isArray(value)
    ? value
    : typeof value === 'object' && value !== null && Array.isArray((value as { messages?: unknown }).messages)
      ? ((value as { messages: unknown[] }).messages)
      : [];
  return list.filter((entry): entry is Message => typeof entry === 'object' && entry !== null);
}

/** Whether a message is the media notice: its key in the media group, or a text naming MP4/H.264. */
export function isMediaNotice(message: Message): boolean {
  return (message.messageKey ?? '').startsWith('media') || /\b(MP4|H\.264|HEVC|AAC)\b/i.test(message.text ?? '');
}

async function messages(ctx: AcceptanceContext): Promise<Message[]> {
  return messagesOf(await ctx.mcp.value('status_messages', { limit: 200 }));
}

/** The media notices that are not among `before`. */
function fresh(all: readonly Message[], before: ReadonlySet<string>): Message[] {
  return all.filter((message) => isMediaNotice(message) && !before.has(String(message.id)));
}

export const rb09929: Scenario = {
  id: 'RB-099-29',
  title: 'MP4 notice',
  covers: [
    'a page with an H.264 MP4 source names the missing codec and that WebM plays - once, not per view',
    'a page with WebM only brings no notice',
  ],
  ownerBoxes: ['the findings panel shows the info finding media / unsupported-format for the MP4 page'],
  async run(ctx) {
    const seen = new Set((await messages(ctx)).map((message) => String(message.id)));
    await loadEverywhere(ctx, `${ctx.origin}/media/mp4.html`);
    const first = await waitFor(
      async () => {
        const found = fresh(await messages(ctx), seen);
        return found.length > 0 ? found : undefined;
      },
      { timeoutMs: NOTICE_TIMEOUT_MS, stepMs: 500, what: 'the MP4 notice' },
    );
    for (const message of await messages(ctx)) seen.add(String(message.id));
    const afterMp4 = first.length;
    await loadEverywhere(ctx, `${ctx.origin}/media/webm.html`);
    await loadEverywhere(ctx, `${ctx.origin}/media/barrier.html`);
    const later = await waitFor(
      async () => {
        const found = fresh(await messages(ctx), seen);
        return found.some((message) => /barrier\.mp4/i.test(message.text ?? '')) ? found : undefined;
      },
      { timeoutMs: NOTICE_TIMEOUT_MS, stepMs: 500, what: 'the notice of the barrier page' },
    );
    // A late twin of the MP4 notice (another view's) names clip.mp4; anything else but the
    // barrier's came from the WebM page.
    const twins = later.filter((message) => /clip\.mp4/i.test(message.text ?? '')).length;
    const webm = later.filter((message) => !/(barrier|clip)\.mp4/i.test(message.text ?? '')).length;
    const files = [writeJson(ctx.out, 'notices.json', { mp4: first, afterWebm: later })];
    const text = first[0]?.text ?? '';
    return {
      ...outcome(
        [
          measure('MP4 notices for every view', afterMp4 + twins, '= 1', afterMp4 + twins === 1),
          measure('it names the codec', text, 'names H.264 or MP4', /H\.264|MP4/i.test(text)),
          measure('it says WebM plays', /WebM/i.test(text), '= true', /WebM/i.test(text)),
          measure('notices of the WebM page', webm, '= 0', webm === 0),
        ],
        ['read notices.json: the text a person sees in the status bar'],
      ),
      files,
    };
  },
};
