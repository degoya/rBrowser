<script setup lang="ts">
// The question before a Chrome Web Store extension is installed on an MCP client's request or
// updated (RB-080-23), or removed on an MCP client's request (RB-080-30): the core's
// `extensionPrompt` names the verified name and version, this bar covers the toolbar strip with
// it, and the person's `extensionDecision` is the only way the install or removal goes on.
// Escape and "Not now" decline. Prompts queue: the update check asks once per
// extension, each is shown after the one before it is answered; a second prompt for the same
// extension takes the earlier one's place, as the core forgets that one. Mounted in `App.vue`.
// The answers are `UButton`s (RB-080-88). Like the adb terms, the bar takes the focus itself, not
// a button, so a stray Enter accepts nothing; when the last prompt is answered, the focus goes
// back to its opener (`useCommandBar.ts`, RB-100-48).
import { computed, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import UButton from '@nuxt/ui/components/Button.vue';
import type { ExtensionPrompt } from '../ipc/protocol';
import { useShell } from '../state/shell';
import CommandBar from '../toolbar/CommandBar.vue';
import { useCommandBar } from '../toolbar/useCommandBar';
import type { Subscribe } from '../whichkey/whichkey';

const props = withDefaults(defineProps<{ subscribe?: Subscribe }>(), { subscribe: undefined });
const shell = useShell();
const { t } = useI18n();

const queue = ref<ExtensionPrompt[]>([]);
const prompt = computed<ExtensionPrompt | null>(() => queue.value[0] ?? null);
const busy = ref(false);
const bar = ref<InstanceType<typeof CommandBar> | null>(null);

const text = computed(() => {
  const open = prompt.value;
  if (open === null) {
    return '';
  }
  if (open.kind === 'update') {
    return t('extensions.prompt.update', { name: open.name, version: open.version, current: open.currentVersion ?? '' });
  }
  if (open.kind === 'remove') {
    return t('extensions.prompt.remove', { name: open.name, version: open.version });
  }
  return t('extensions.prompt.install', { name: open.name, version: open.version });
});
const ACCEPT_KEYS = {
  install: 'extensions.prompt.install_button',
  update: 'extensions.prompt.update_button',
  remove: 'extensions.prompt.remove_button',
} as const;
const acceptLabel = computed(() => t(ACCEPT_KEYS[prompt.value?.kind ?? 'install']));

const strip = useCommandBar(props.subscribe, (message) => {
  if (message.type === 'extensionPrompt') {
    const { type: _type, ...next } = message;
    const earlier = queue.value.findIndex((open) => open.id === next.id);
    if (earlier === -1) {
      queue.value.push(next);
    } else {
      queue.value.splice(earlier, 1, next);
      if (earlier === 0) {
        busy.value = false;
      }
    }
  }
});

// The first prompt takes the focus, the next keeps it; the last answered gives it back.
watch(
  () => prompt.value?.promptId ?? null,
  (current, before) => {
    if (current === before) {
      return;
    }
    if (current === null) {
      strip.release();
    } else {
      strip.capture(() => bar.value?.el?.focus());
    }
  },
);

async function decide(accepted: boolean): Promise<void> {
  const open = prompt.value;
  if (open === null || busy.value) {
    return;
  }
  busy.value = true;
  const sent = await shell.send({ type: 'extensionDecision', promptId: open.promptId, accepted });
  busy.value = false;
  if (sent || !accepted) {
    queue.value = queue.value.filter((queued) => queued.promptId !== open.promptId);
  }
}
</script>

<template>
  <CommandBar
    v-if="prompt !== null"
    ref="bar"
    role="alertdialog"
    :aria-label="text"
    data-testid="extension-prompt"
    tabindex="-1"
    @escape="decide(false)"
  >
    <span class="min-w-0 flex-1 truncate" data-testid="extension-prompt-text">{{ text }}</span>
    <UButton size="sm" class="shrink-0" :disabled="busy" data-testid="extension-prompt-accept" @click="decide(true)">
      {{ acceptLabel }}
    </UButton>
    <UButton
      size="sm"
      color="neutral"
      variant="ghost"
      class="shrink-0"
      :disabled="busy"
      data-testid="extension-prompt-decline"
      @click="decide(false)"
    >
      {{ t('extensions.prompt.decline') }}
    </UButton>
  </CommandBar>
</template>
