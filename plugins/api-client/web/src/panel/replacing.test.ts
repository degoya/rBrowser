import { mount } from '@vue/test-utils';
import ui from '@nuxt/ui/vue-plugin';
import { afterEach, describe, expect, it } from 'vitest';
import { nextTick } from 'vue';
import { createReplacing } from '../../../../web-common/replace/replacing';
import ReplaceQuestion from '../../../../web-common/replace/ReplaceQuestion.vue';

// RB-100-73, docs/design.md rule 17: unsaved work is not lost without a question.
describe('the question before unsaved edits go', () => {
  const props = { title: 'Replace?', description: 'Not saved.', replace: 'Replace', keep: 'Keep mine' };
  const ask = (more: Record<string, unknown> = {}) => mount(ReplaceQuestion, { props: { ...props, ...more }, global: { plugins: [ui] }, attachTo: document.body });
  let button: HTMLButtonElement;
  const focused = async (): Promise<string | undefined> => {
    await nextTick();
    await nextTick();
    return document.activeElement?.id;
  };
  const opener = (): void => {
    button = document.createElement('button');
    button.id = 'opener';
    document.body.append(button);
    button.focus();
  };
  afterEach(() => button.remove());

  it('takes the focus on Keep and gives it back', async () => {
    opener();
    const wrapper = ask();
    expect(await focused()).toBe('draft-keep');
    await wrapper.get('#draft-replace').trigger('click');
    await wrapper.get('#draft-keep').trigger('click');
    expect(wrapper.emitted('answer')).toEqual([[true], [false]]);
    wrapper.unmount();
    expect(await focused()).toBe('opener');
  });

  it('leaves the focus alone when the host asked', async () => {
    opener();
    const wrapper = ask({ takeFocus: false, name: 'other' });
    expect(await focused()).toBe('opener');
    expect(wrapper.find('#other-question').attributes('role')).toBe('alertdialog');
    wrapper.unmount();
  });
});

describe('what waits over unsaved edits', () => {
  it('runs at once without edits, else after the word; the latest choice wins', () => {
    let edited = false;
    const ran: string[] = [];
    const { waiting, replace, answer } = createReplacing(() => edited);
    replace('a', () => ran.push('a'));
    expect(ran).toEqual(['a']);
    edited = true;
    replace('b', () => ran.push('b'));
    replace(null, () => ran.push('new'));
    expect(waiting.value?.name).toBeNull();
    expect(ran).toEqual(['a']);
    answer(true);
    expect(ran).toEqual(['a', 'new']);
    replace('c', () => ran.push('c'));
    answer(false);
    expect(waiting.value).toBeNull();
    expect(ran).toEqual(['a', 'new']);
  });
});
