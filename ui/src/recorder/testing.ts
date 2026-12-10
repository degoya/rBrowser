// Test helpers of the Recorder panel's tests (RB-100-53): the page mounted in its window over the
// shared fake core, and the answers the core gives most often.

import type { VueWrapper } from '@vue/test-utils';
import type { CoreToShell, JsonValue, Origin, RecordingList } from '../ipc/protocol';
import { fakeCore, settle, type FakeAnswer } from '../test/fakeCore';
import { mountWithShell } from '../test/mountShell';
import RecorderPage from './RecorderPage.vue';

let current: VueWrapper | null = null;

/** Unmounts the page the last `mountRecorder` mounted; for `afterEach`. */
export function unmountRecorder(): void {
  current?.unmount();
  current = null;
}

/** The page in its window over a fake core that answers each request with `answer` (`ack` when
 * it gives nothing); `props` are the page's props beside its client and `subscribe`. */
export async function mountRecorder(answer: FakeAnswer, props: Record<string, unknown> = {}) {
  const core = fakeCore(answer);
  const result = await mountWithShell(RecorderPage, {
    mount: { props: { client: core.client, subscribe: core.subscribe, ...props } },
  });
  current = result.wrapper;
  await settle();
  return { wrapper: result.wrapper, core, asked: core.sent };
}

/** Opens the recording `name` from the list. */
export async function pick(wrapper: VueWrapper, name: string): Promise<void> {
  await wrapper.get(`[data-testid="recording-${name}"]`).trigger('click');
  await settle();
}

/** The answer to `getRecordings`. */
export function recordingsAnswer(list: RecordingList): CoreToShell {
  return { type: 'recordings', ...list };
}

/** The answer to `getSettings`: `values` by key, each from `origin`. */
export function settingsAnswer(values: Record<string, JsonValue>, origin: Origin = 'project'): CoreToShell {
  return { type: 'settings', values: Object.entries(values).map(([key, value]) => ({ key, value, origin })) };
}
