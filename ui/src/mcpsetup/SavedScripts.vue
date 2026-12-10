<script setup lang="ts">
// The saved scripts of MCP code mode under `mcp.scripts.dir` in Settings > Security & Privacy
// (RB-100-69): each file of the folder with its state as a badge and a word - offered as
// `script_<name>`, off, not trusted, invalid (the parser's reason, only in a trusted workspace)
// or its name taken (the tool named) - so a person sees why a tool is missing. The list follows
// the folder by itself: the core sends it again whenever it changes (`savedScripts`, a watch
// while this is shown). Code mode off links its switch; an untrusted workspace opens the trust
// dialog, where only a person trusts - nothing here grants trust or changes a file. The folder
// button runs `mcp.open_scripts_folder`. Never a script's description or schema.
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import UBadge from '@nuxt/ui/components/Badge.vue';
import UButton from '@nuxt/ui/components/Button.vue';
import type { IpcClient } from '../ipc/client';
import type { SavedScriptEntry, SavedScriptState, SavedScriptsList, ShellToCore } from '../ipc/protocol';
import { SETTINGS_ICONS } from '../settings/icons';
import SettingLink from '../settings/SettingLink.vue';
import { watchSavedScripts, type SavedScriptsWatch } from './scriptsWatch';

/** The command of the folder button (RB-110-21, Leader X Y). */
const OPEN_FOLDER_COMMAND = 'mcp.open_scripts_folder';
/** The command that opens the workspace trust dialog (RB-010-09). */
const TRUST_COMMAND = 'trust.show';
/** Code mode's switch. */
const ENABLED_KEY = 'mcp.scripts.enabled';

const props = defineProps<{ client: IpcClient }>();
const { t } = useI18n();

const list = ref<SavedScriptsList | null>(null);
const failed = ref(false);
let watch: SavedScriptsWatch | null = null;

const STATE_COLOR: Record<SavedScriptState, 'success' | 'neutral' | 'warning' | 'error'> = {
  offered: 'success',
  disabled: 'neutral',
  untrusted: 'warning',
  invalid: 'error',
  conflict: 'warning',
};

/** What a row says beside its badge: the reason, the tool that has the name - or nothing. */
function detail(entry: SavedScriptEntry): string {
  if (entry.state === 'conflict') return t('settings.saved_scripts.conflict', { tool: entry.tool ?? '' });
  if (entry.state !== 'invalid') return '';
  return entry.reason ?? t('settings.saved_scripts.reason_hidden');
}

const scripts = computed(() => list.value?.scripts ?? []);

/** The first binding of the two commands, once the core said: their tooltips name it. */
const bindings = ref<ReadonlyMap<string, string>>(new Map());

function tooltip(id: string, label: string): string {
  const shortcut = bindings.value.get(id);
  return shortcut === undefined ? label : t('shell.menu.button.with_shortcut', { label, shortcut });
}

function run(id: string): void {
  props.client.request({ type: 'runCommand', id }).catch(() => undefined);
}

function open(message: ShellToCore): void {
  props.client.request(message).catch(() => undefined);
}

onMounted(() => {
  props.client
    .expect({ type: 'listCommands' }, 'commands')
    .then((answer) => {
      bindings.value = new Map(
        answer.commands.flatMap((command): [string, string][] => {
          const first = command.bindings[0];
          return first === undefined ? [] : [[command.id, first]];
        }),
      );
    })
    .catch(() => undefined);
  watch = watchSavedScripts(props.client, (answer) => {
    list.value = answer;
    failed.value = false;
  });
  watch.started.catch(() => {
    failed.value = true;
  });
});

onBeforeUnmount(() => {
  watch?.stop();
  watch = null;
});
</script>

<template>
  <section class="flex flex-col gap-2" :aria-label="t('settings.saved_scripts.title')" data-testid="saved-scripts">
    <h3 class="text-sm font-semibold text-highlighted">{{ t('settings.saved_scripts.title') }}</h3>
    <p v-if="failed" class="text-sm text-error" role="alert" data-testid="saved-scripts-failed">{{ t('settings.saved_scripts.failed') }}</p>
    <p v-else-if="list === null" class="text-sm text-muted" role="status" data-testid="saved-scripts-loading">{{ t('settings.saved_scripts.loading') }}</p>
    <template v-else>
      <p class="text-xs text-muted">{{ t('settings.saved_scripts.hint', { dir: list.dir }) }}</p>
      <div v-if="!list.enabled" class="flex flex-wrap items-center gap-x-2 text-sm" data-testid="saved-scripts-off">
        <span>{{ t('settings.saved_scripts.off') }}</span>
        <SettingLink :setting-key="ENABLED_KEY" @open="open" />
      </div>
      <div v-if="!list.trusted" class="flex flex-wrap items-center gap-x-2 text-sm" data-testid="saved-scripts-untrusted">
        <span>{{ t('settings.saved_scripts.untrusted') }}</span>
        <UButton
          size="sm"
          color="neutral"
          variant="link"
          class="px-0"
          :label="t('commands.trust.show')"
          :title="tooltip(TRUST_COMMAND, t('commands.trust.show'))"
          data-testid="saved-scripts-trust"
          @click="run(TRUST_COMMAND)"
        />
      </div>
      <p v-if="list.badDir" class="text-sm text-error" role="alert" data-testid="saved-scripts-bad-dir">
        {{ t('settings.saved_scripts.bad_dir', { dir: list.dir }) }}
      </p>
      <p v-else-if="scripts.length === 0" class="text-sm text-muted" data-testid="saved-scripts-empty">
        {{ t('settings.saved_scripts.empty', { dir: list.dir }) }}
      </p>
      <ul v-else class="flex flex-col divide-y divide-default text-sm" :aria-label="t('settings.saved_scripts.list_label')" data-testid="saved-scripts-list">
        <li
          v-for="entry in scripts"
          :key="entry.name"
          class="flex flex-wrap items-baseline gap-x-2 gap-y-1 py-1.5"
          :data-script="entry.name"
          :data-state="entry.state"
        >
          <code class="text-xs">{{ entry.path }}</code>
          <UBadge :color="STATE_COLOR[entry.state]" variant="subtle" size="sm" :label="t(`settings.saved_scripts.state.${entry.state}`)" />
          <span v-if="detail(entry) !== ''" class="basis-full text-xs text-muted" data-testid="saved-script-detail">{{ detail(entry) }}</span>
        </li>
      </ul>
    </template>
    <div>
      <UButton
        :icon="SETTINGS_ICONS.browseFolder"
        color="neutral"
        variant="outline"
        size="sm"
        :label="t('commands.mcp.open_scripts_folder')"
        :title="tooltip(OPEN_FOLDER_COMMAND, t('commands.mcp.open_scripts_folder'))"
        data-testid="saved-scripts-open-folder"
        @click="run(OPEN_FOLDER_COMMAND)"
      />
    </div>
  </section>
</template>
