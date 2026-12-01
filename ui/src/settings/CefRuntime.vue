<script setup lang="ts">
// Under `engines.chromium.ownRuntime` in Engines > Chromium/CEF (RB-100-11): which CEF runtime
// runs, and for the setting's folder either why it cannot start (another version, a missing
// file, another architecture) or its path and the SHA-256 of its CEF library with "Use this
// runtime" - the person's confirmation, which the core keeps only while the folder and the hash
// are still the ones shown. It applies at the next start ("Restart now", `app.restart`). Asked
// again a moment after the setting changed (`getCefRuntime`, debounced: the core reads and
// hashes the folder); an answer to an older request, or for another folder than the field's,
// is dropped. The pages window alone sends these. Nuxt UI `UAlert`s; nothing is typed here,
// the folder is the field above.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import UAlert from '@nuxt/ui/components/Alert.vue';
import UButton from '@nuxt/ui/components/Button.vue';
import type { IpcClient } from '../ipc/client';
import type { CefRuntimeState } from '../ipc/protocol';
import { CEF_RUNTIME_RECHECK_MS } from '../ipc/cefRuntime';
import { SETTINGS_ICONS } from './icons';

/** The command of "Restart now" (RB-094-23). */
const RESTART_COMMAND = 'app.restart';

const props = defineProps<{ client: IpcClient; value: unknown }>();
const { t } = useI18n();

const state = ref<CefRuntimeState | null>(null);
const busy = ref(false);
const failed = ref(false);
const confirmedHere = ref(false);
/** The state could not be read: said, never shown as "nothing here". */
const loadFailed = ref(false);

/** The number of the last request; an answer to an earlier one is dropped. */
let asked = 0;
let pending: ReturnType<typeof setTimeout> | undefined;

/** The folder the field names now, as the core trims it. */
function fieldPath(): string {
  return typeof props.value === 'string' ? props.value.trim() : '';
}

async function load(): Promise<void> {
  asked += 1;
  const mine = asked;
  try {
    const answer = await props.client.expect({ type: 'getCefRuntime' }, 'cefRuntime');
    if (mine !== asked || (answer.path ?? '') !== fieldPath()) {
      return;
    }
    state.value = answer;
    loadFailed.value = false;
  } catch {
    if (mine !== asked) {
      return;
    }
    state.value = null;
    loadFailed.value = true;
  }
}

async function confirm(): Promise<void> {
  const shown = state.value;
  if (shown?.path === undefined || shown.sha256 === undefined || busy.value) {
    return;
  }
  busy.value = true;
  failed.value = false;
  try {
    asked += 1;
    const answer = await props.client.expect(
      { type: 'confirmCefRuntime', path: shown.path, sha256: shown.sha256 },
      'cefRuntime',
    );
    state.value = answer;
    confirmedHere.value = answer.confirmed;
  } catch {
    failed.value = true;
    await load();
  } finally {
    busy.value = false;
  }
}

async function restart(): Promise<void> {
  await props.client.request({ type: 'runCommand', id: RESTART_COMMAND, args: {} }).catch(() => undefined);
}

const running = computed(() => {
  const now = state.value;
  if (now === null) return '';
  return now.running === 'own'
    ? t('cefruntime.running.own', { path: now.runningPath ?? '' })
    : t('cefruntime.running.bundled', { version: now.expected });
});
const problem = computed(() => {
  const found = state.value?.problem;
  return found === undefined ? '' : t(found.key, found.args ?? {});
});
const asking = computed(
  () => state.value !== null && state.value.sha256 !== undefined && !state.value.confirmed,
);

watch(
  () => props.value,
  () => {
    confirmedHere.value = false;
    failed.value = false;
    clearTimeout(pending);
    pending = setTimeout(() => void load(), CEF_RUNTIME_RECHECK_MS);
  },
);
onMounted(load);
onBeforeUnmount(() => clearTimeout(pending));
</script>

<template>
  <p v-if="loadFailed" class="text-xs text-error" role="alert" data-testid="cef-runtime-load-failed">
    {{ t('cefruntime.load_failed') }}
  </p>
  <div v-else-if="state" class="flex flex-col gap-2" data-testid="cef-runtime">
    <p class="text-xs text-muted" data-testid="cef-runtime-running">{{ running }}</p>
    <p v-if="!state.supported" class="text-xs text-muted" data-testid="cef-runtime-unsupported">
      {{ t('cefruntime.unsupported') }}
    </p>
    <UAlert
      v-else-if="problem"
      role="alert"
      color="warning"
      variant="subtle"
      :icon="SETTINGS_ICONS.warning"
      :description="problem"
      data-testid="cef-runtime-problem"
    />
    <UAlert
      v-else-if="asking"
      color="warning"
      variant="subtle"
      :icon="SETTINGS_ICONS.warning"
      :title="t('cefruntime.confirm.title')"
      data-testid="cef-runtime-confirm"
    >
      <template #description>
        <div class="flex flex-col gap-2">
          <p>{{ t('cefruntime.confirm.text') }}</p>
          <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
            <dt class="text-muted">{{ t('cefruntime.confirm.path') }}</dt>
            <dd class="font-mono break-all text-default" data-testid="cef-runtime-path">{{ state.path }}</dd>
            <dt class="text-muted">{{ t('cefruntime.confirm.sha256') }}</dt>
            <dd class="font-mono break-all text-default" data-testid="cef-runtime-sha256">{{ state.sha256 }}</dd>
          </dl>
          <p v-if="failed" class="text-xs text-error" role="alert" data-testid="cef-runtime-failed">
            {{ t('cefruntime.confirm.failed') }}
          </p>
        </div>
      </template>
      <template #actions>
        <UButton
          size="xs"
          color="warning"
          :label="t('cefruntime.confirm.use')"
          :loading="busy"
          :disabled="busy"
          data-testid="cef-runtime-use"
          @click="confirm"
        />
      </template>
    </UAlert>
    <div v-else-if="state.confirmed" class="flex flex-wrap items-center gap-2" data-testid="cef-runtime-confirmed">
      <span class="text-xs text-success">{{ t('cefruntime.confirmed', { sha256: state.sha256?.slice(0, 16) ?? '' }) }}</span>
      <UButton
        v-if="confirmedHere"
        size="xs"
        color="warning"
        variant="soft"
        :label="t('settings.restart.now')"
        data-testid="cef-runtime-restart"
        @click="restart"
      />
    </div>
  </div>
</template>
