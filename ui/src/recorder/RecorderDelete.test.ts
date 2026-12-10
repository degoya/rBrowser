// Deleting a recording in the Recorder panel (RB-090-91): "Delete" beside each recording asks in
// the panel first (`automation.recorder.confirmDelete`), sends `recorder.delete`, waits while the
// recording is being recorded or plays, and the core's `recordingsChanged` lists again - the
// recording open in the panel closes when it is gone.
import { afterEach, describe, expect, it } from 'vitest';
import type { FlowRunState, RecordingList, ShellToCore } from '../ipc/protocol';
import { settle } from '../test/fakeCore';
import type { Recording } from './recording';
import { mountRecorder, recordingsAnswer, settingsAnswer, unmountRecorder } from './testing';

function recording(name: string): Recording {
  return {
    version: 1,
    name,
    breakpoints: [],
    startedAtMs: 1,
    appVersion: '0.9.0',
    steps: [{ id: 1, action: { type: 'navigate', url: 'http://shop.test/' }, view: 'desktop', atMs: 0 }],
  };
}

const LIST: RecordingList = {
  project: true,
  folder: '.rbrowser/out/recordings',
  recordings: [
    { name: 'login', steps: 1, modifiedMs: 1763380900000 },
    { name: 'old', steps: 1, modifiedMs: 1763380800000 },
  ],
};

interface Options {
  list?: RecordingList;
  run?: FlowRunState;
  /** `automation.recorder.confirmDelete`; absent from the settings when undefined. */
  confirmDelete?: boolean;
}

afterEach(unmountRecorder);

async function mounted(options: Options = {}) {
  let list = options.list ?? LIST;
  const { wrapper, core, asked } = await mountRecorder(
    (message) => {
      switch (message.type) {
        case 'getRecordings':
          return recordingsAnswer(list);
        case 'getRecording':
          return { type: 'recording', name: message.name, recording: recording(message.name) };
        case 'getFlowRun':
          return { type: 'flowRun', ...(options.run ?? { project: true }) };
        case 'getSettings':
          return settingsAnswer(
            options.confirmDelete === undefined ? {} : { 'automation.recorder.confirmDelete': options.confirmDelete },
          );
        default:
          return undefined;
      }
    },
    { inlineDialog: true },
  );
  return {
    wrapper,
    asked,
    push: core.emit,
    listNext: (next: RecordingList) => {
      list = next;
    },
  };
}

const commands = (asked: ShellToCore[]) => asked.filter((message) => message.type === 'runCommand');

describe('deleting a recording (RB-090-91)', () => {
  it('asks in the panel, sends recorder.delete and closes the recording once it is gone', async () => {
    const { wrapper, asked, push, listNext } = await mounted();
    await wrapper.get('[data-testid="recording-old"]').trigger('click');
    await settle();
    expect(wrapper.find('[data-testid="recorder-steps"]').exists()).toBe(true);
    const entry = () => wrapper.get('[data-testid="recording-entry-old"]');
    await entry().get('[data-testid="delete"]').trigger('click');
    await settle();
    const question = entry().get('[data-testid="delete-confirm"]');
    expect(question.text()).toContain('Delete the recording "old"?');
    expect(question.text()).toContain('cannot be undone');
    await question.get('[data-testid="delete-no"]').trigger('click');
    await settle();
    expect(commands(asked)).toEqual([]);
    await entry().get('[data-testid="delete"]').trigger('click');
    await settle();
    await entry().get('[data-testid="delete-yes"]').trigger('click');
    await settle();
    expect(commands(asked)).toEqual([{ type: 'runCommand', id: 'recorder.delete', args: { recordingId: 'old' } }]);
    listNext({ ...LIST, recordings: LIST.recordings.slice(0, 1) });
    push({ type: 'recordingsChanged' });
    await settle();
    expect(wrapper.find('[data-testid="recording-old"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="recorder-steps"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="recorder-pick"]').exists()).toBe(true);
  });

  it('keeps the open recording and its edits when the list cannot be read', async () => {
    const { wrapper, push, listNext } = await mounted();
    await wrapper.get('[data-testid="recording-old"]').trigger('click');
    await settle();
    listNext({ ...LIST, recordings: [], error: 'the folder could not be read' });
    push({ type: 'recordingsChanged' });
    await settle();
    expect(wrapper.find('[data-testid="recorder-steps"]').exists()).toBe(true);
  });

  it('deletes at once when automation.recorder.confirmDelete is off', async () => {
    const { wrapper, asked } = await mounted({ confirmDelete: false });
    await wrapper.get('[data-testid="recording-entry-login"] [data-testid="delete"]').trigger('click');
    await settle();
    expect(wrapper.find('[data-testid="delete-confirm"]').exists()).toBe(false);
    expect(commands(asked)).toEqual([{ type: 'runCommand', id: 'recorder.delete', args: { recordingId: 'login' } }]);
  });

  // RB-094-23: a changed setting applies in the open panel, without opening it again.
  it('follows a changed automation.recorder.confirmDelete at once', async () => {
    const options: Options = { confirmDelete: true };
    const { wrapper, asked, push } = await mounted(options);
    options.confirmDelete = false;
    push({ type: 'settingsChanged', keys: ['automation.recorder.confirmDelete'] });
    await settle();
    await wrapper.get('[data-testid="recording-entry-login"] [data-testid="delete"]').trigger('click');
    await settle();
    expect(wrapper.find('[data-testid="delete-confirm"]').exists()).toBe(false);
    expect(commands(asked)).toEqual([{ type: 'runCommand', id: 'recorder.delete', args: { recordingId: 'login' } }]);
  });

  it('keeps Delete waiting while the recording is being recorded or plays, and says why', async () => {
    const recordingNow = await mounted({ list: { ...LIST, recordingNow: 'login' } });
    const login = recordingNow.wrapper.get('[data-testid="recording-entry-login"] [data-testid="delete"]');
    expect(login.attributes('disabled')).toBeDefined();
    expect(login.attributes('title')).toContain('being recorded');
    const old = recordingNow.wrapper.get('[data-testid="recording-entry-old"] [data-testid="delete"]');
    expect(old.attributes('disabled')).toBeUndefined();
    expect(old.attributes('aria-label')).toBe('Delete old');
    unmountRecorder();
    const playing = await mounted({
      run: { project: true, running: { runId: 'r1', flow: 'old', views: [], startedAtMs: 0 } },
    });
    const played = playing.wrapper.get('[data-testid="recording-entry-old"] [data-testid="delete"]');
    expect(played.attributes('disabled')).toBeDefined();
    expect(played.attributes('title')).toContain('is playing');
  });
});
