<script setup lang="ts">
// The Flows panel (RB-090-60, RB-040-07's panel), a core panel of the panels page
// (`panels/core.ts`, `panels.flows`, Ctrl+Shift+Space F F): the project's flows
// (`.rbrowser/flows/<name>.ts`, `listFlows`) with "Run" and "Run all" in the views of the scope
// chosen above the list - every view, the visible ones or chosen breakpoints, the one pick list
// (`ScopePicker.vue`, remembered as `flows`, RB-099-10) -, the run going on with each view's status (waiting, running, passed,
// failed, skipped), how long it runs and the flows of "Run all" still waiting - asked again every
// second while it runs - and "Stop"; while it runs the Run buttons wait and say why (RB-090-71).
// Then the last result: passed or failed per view, where a failed
// view broke (its step and line, the message) and its screenshot's file, with "Open folder"
// (`flows.open_results`). "Delete" on each flow (RB-090-91, `flows.delete`) asks in the panel
// first while `automation.flows.confirmDelete` is on (`DeleteEntry.vue`) and waits while that flow
// runs; the core's notice says how it went and its `flowRunChanged` lists the flows again. Every
// action is a command of the registry (`flows.*`), as the keys, the palette and the page menu run
// them; the trust gate stays the core's.
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { useLocaleFormat } from '../i18n/intl';
import { useErrorText } from '../notify/errorText';
import UBadge from '@nuxt/ui/components/Badge.vue';
import UButton from '@nuxt/ui/components/Button.vue';
import type { IpcClient } from '../ipc/client';
import type { FlowRunState, FlowSummary, JsonValue } from '../ipc/protocol';
import { elapsedSeconds } from '../activity/activities';
import { clock } from '../portal/portal';
import { RECORDER_ICONS } from '../recorder/icons';
import ScopePicker from '../scope/ScopePicker.vue';
import { useScope } from '../scope/useScope';
import { scopeOf, withScope } from '../../../plugins/web-common/panel-ui/src/scope';
import { useShell } from '../state/shell';
import { windowEvents, type Subscribe } from '../whichkey/whichkey';
import { FLOWS_CONFIRM_KEY, confirmsDelete } from './confirmDelete';
import DeleteEntry from './DeleteEntry.vue';
import { failurePlace, statusLook, viewLabel } from './flows';
import { flowsChannel } from './host';

defineOptions({ inheritAttrs: false });
const props = withDefaults(
  defineProps<{
    client: IpcClient;
    subscribe?: Subscribe;
    /** How often a run going on is asked for, in ms. */
    pollMs?: number;
    /** The clock of the elapsed time, ms since the epoch. */
    now?: () => number;
  }>(),
  { subscribe: undefined, pollMs: 1000, now: () => Date.now() },
);
const { t, te } = useI18n();
const { list: localeList } = useLocaleFormat();
const joinList = (items: readonly string[]): string => localeList(items, 'unit');
const shell = useShell();
const channel = flowsChannel(props.client, props.subscribe ?? windowEvents);
/** Times and durations in the UI language, not the system's (RB-110-19). */
const format = useLocaleFormat();
const WHEN = { dateStyle: 'medium', timeStyle: 'short' } as const;

const flows = ref<FlowSummary[] | null>(null);
const state = ref<FlowRunState | null>(null);
/** Why the last read failed; gone once everything was read again. */
const loadError = ref<string | null>(null);
/** Why the last command failed; gone with the next command. */
const commandError = ref<string | null>(null);
const errors = computed(() => new Set([commandError.value, loadError.value].filter((text) => text !== null)));
/** One view instead of the scope (a view of a free size too), as the panel always offered. */
const view = ref<number | null>(null);
/** Where "Run" and "Run all" run. */
const scope = useScope('flows', () => (shell.state.value?.breakpoints ?? []).map((breakpoint) => breakpoint.id));
/** "Delete" asks first (`automation.flows.confirmDelete`). */
const confirmDelete = ref(true);

const views = computed(() => shell.state.value?.views ?? []);
const breakpoints = computed(() => shell.state.value?.breakpoints ?? []);
/** The scope chosen, in words: "Run login in Visible views". */
const targetName = computed(() =>
  view.value !== null
    ? (views.value.find((item) => item.id === view.value)?.label ?? String(view.value))
    : scope.value.mode === 'chosen'
    ? joinList(scope.value.breakpoints)
    : scope.value.mode === 'all'
      ? t('flows.panel.all_views')
      : t('scope.picker.visible'),
);
/** Chosen breakpoints without one: nothing to run. */
const noScope = computed(() => view.value === null && scopeOf(scope.value) === null);
/** The single views offered beside the scopes. */
const viewChoices = computed(() => views.value.map((item) => ({ id: item.id, label: item.label })));
/** The arguments of a run: the view chosen, else the scope's. */
function where(args: Record<string, JsonValue>): Record<string, JsonValue> {
  return view.value === null ? withScope<Record<string, JsonValue>>(args, scope.value) : { ...args, views: [view.value] };
}
// A view that closed is no choice any more: back to the scope.
watch(views, (now) => {
  if (view.value !== null && !now.some((item) => item.id === view.value)) view.value = null;
});
const running = computed(() => state.value?.running ?? null);
const last = computed(() => state.value?.last ?? null);
/** The clock of the elapsed time; ticks with each poll while a run goes on. */
const nowMs = ref(props.now());
const elapsed = computed(() =>
  running.value === null ? '' : clock(elapsedSeconds(running.value.startedAtMs, nowMs.value)),
);
/** Why Run and Run all wait: the run going on. */
const busy = computed(() => (running.value === null ? null : t('flows.panel.busy', { flow: running.value.flow })));
/** Why "Delete" of `flow` waits: it runs. */
function deleteBlocked(flow: string): string | null {
  const waits = running.value?.flow === flow || (running.value?.queued ?? []).includes(flow);
  return waits ? t('flows.panel.delete_running', { flow }) : null;
}

function statusText(status: string): string {
  const key = `flows.panel.status.${status}`;
  return te(key) ? t(`flows.panel.status.${status}`) : status;
}

/** A caught failure in the person's language (RB-110-19). */
const reason = useErrorText().errorText;

async function load(): Promise<void> {
  nowMs.value = props.now();
  // A list that cannot be read leaves the state of a run going on readable, and the other way.
  const [list, now] = await Promise.allSettled([channel.flows(), channel.state()]);
  if (list.status === 'fulfilled') flows.value = list.value;
  if (now.status === 'fulfilled') state.value = now.value;
  const failed = [list, now].find((read) => read.status === 'rejected');
  loadError.value = failed ? t('flows.panel.error', { reason: reason(failed.reason) }) : null;
}

async function refresh(): Promise<void> {
  // After a failed read the list may be missing too: everything is read again.
  if (loadError.value !== null) return load();
  nowMs.value = props.now();
  try {
    state.value = await channel.state();
  } catch (caught) {
    loadError.value = t('flows.panel.error', { reason: reason(caught) });
  }
}

function run(id: string, args?: JsonValue): void {
  commandError.value = null;
  channel.run(id, args).catch((caught: unknown) => {
    commandError.value = t('flows.panel.error', { reason: reason(caught) });
  });
}

function runFlow(name: string): void {
  run('flows.run', where({ name }));
}

function runAll(): void {
  const args = where({});
  run('flows.run_all', Object.keys(args).length === 0 ? undefined : args);
}

let timer: ReturnType<typeof setInterval> | undefined;
watch(running, (now) => {
  if (now !== null && timer === undefined) {
    timer = setInterval(() => void refresh(), props.pollMs);
  } else if (now === null && timer !== undefined) {
    clearInterval(timer);
    timer = undefined;
  }
});
const stop = channel.onChanged(() => void load());
function loadConfirm(): void {
  void confirmsDelete(props.client, FLOWS_CONFIRM_KEY).then((ask) => {
    confirmDelete.value = ask;
  });
}
// A changed `automation.flows.confirmDelete` applies in the open panel at once (RB-094-23).
const stopSettings = (props.subscribe ?? windowEvents)((message) => {
  if (message.type === 'settingsChanged' && message.keys.includes(FLOWS_CONFIRM_KEY)) {
    loadConfirm();
  }
});
onMounted(() => {
  shell.loadCommands();
  void load();
  loadConfirm();
});
onBeforeUnmount(() => {
  stop();
  stopSettings();
  clearInterval(timer);
});
</script>

<template>
  <div class="flex h-full min-h-0 flex-col overflow-auto bg-default text-default" data-testid="flows-page">
    <header class="flex flex-wrap items-center gap-2 border-b border-default px-3 py-2">
      <h2 class="text-sm font-semibold">{{ t('flows.panel.title') }}</h2>
      <span class="ms-auto flex flex-wrap gap-1">
        <UButton
          v-if="running !== null"
          :icon="RECORDER_ICONS.flowCancel"
          size="sm"
          color="error"
          variant="solid"
          :label="t('flows.panel.stop')"
          data-testid="flows-stop"
          @click="run('flows.cancel')"
        />
        <UButton
          :icon="RECORDER_ICONS.flowRun"
          size="sm"
          :label="t('flows.panel.run_all')"
          :title="busy ?? undefined"
          :disabled="(flows?.length ?? 0) === 0 || running !== null || noScope"
          data-testid="flows-run-all"
          @click="runAll"
        />
      </span>
    </header>
    <p v-for="error in errors" :key="error" class="px-3 py-2 text-sm text-error" role="alert" data-testid="flows-error">{{ error }}</p>
    <p v-if="busy !== null" class="px-3 py-2 text-xs text-muted" data-testid="flows-busy">{{ busy }}</p>
    <p v-if="state === null && errors.size === 0" class="p-3 text-sm text-muted" data-testid="flows-loading">
      {{ t('flows.panel.loading') }}
    </p>
    <p v-else-if="state !== null && !state.project" class="p-3 text-sm text-muted" data-testid="flows-no-project">
      {{ t('flows.panel.no_project') }}
    </p>
    <template v-else-if="state !== null">
      <ScopePicker
        v-if="breakpoints.length > 0 || views.length > 0"
        v-model="scope"
        v-model:view="view"
        :views="viewChoices"
        :breakpoints="breakpoints"
        :label="t('flows.panel.target')"
        class="border-b border-default px-3 py-2"
        data-testid="flow-target"
      />
      <p v-if="flows !== null && flows.length === 0" class="p-3 text-sm text-muted" data-testid="flows-empty">
        {{ t('flows.panel.empty') }}
      </p>
      <ul :aria-label="t('flows.panel.list')">
        <li
          v-for="flow in flows ?? []"
          :key="flow.name"
          class="flex flex-wrap items-center gap-2 border-b border-default px-3 py-2"
          :data-testid="`flow-${flow.name}`"
        >
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm font-medium">{{ flow.name }}</span>
            <span v-if="flow.description" class="truncate text-xs text-muted">{{ flow.description }}</span>
          </span>
          <UButton
            :icon="RECORDER_ICONS.flowRun"
            size="sm"
            color="neutral"
            variant="outline"
            :label="t('flows.panel.run')"
            :title="busy ?? t('flows.panel.run_flow', { flow: flow.name, target: targetName })"
            :disabled="running !== null || noScope"
            data-testid="flow-run"
            @click="runFlow(flow.name)"
          />
          <DeleteEntry
            :name="flow.name"
            command="flows.delete"
            :question="t('flows.panel.delete_question', { flow: flow.name })"
            :confirm="confirmDelete"
            :blocked="deleteBlocked(flow.name)"
            @delete="run('flows.delete', { name: flow.name })"
          />
        </li>
      </ul>
      <section v-if="running !== null" class="border-b border-default px-3 py-2" aria-live="polite" data-testid="flows-running">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="text-sm font-medium">{{ t('flows.panel.running', { flow: running.flow }) }}</h3>
          <!-- The time ticks every second: not announced each time. -->
          <span class="text-xs text-muted tabular-nums" aria-live="off" data-testid="flows-elapsed">
            {{ t('flows.panel.elapsed', { time: elapsed }) }}
          </span>
        </div>
        <ul class="mt-1 flex flex-wrap gap-2">
          <li v-for="view in running.views" :key="view.view" :data-testid="`running-view-${view.view}`">
            <UBadge
              :color="statusLook(view.status).color"
              :icon="statusLook(view.status).icon"
              variant="soft"
              :label="`${viewLabel(views, view.view)}: ${statusText(view.status)}`"
            />
          </li>
        </ul>
        <p v-if="(running.queued?.length ?? 0) > 0" class="mt-1 text-xs text-muted" data-testid="flows-queued">
          {{ t('flows.panel.queued', { flows: joinList(running.queued ?? []) }) }}
        </p>
      </section>
      <section v-if="last !== null" class="px-3 py-2" data-testid="flows-result">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="text-sm font-medium">{{ t('flows.panel.result', { flow: last.flow }) }}</h3>
          <UBadge
            :color="last.passed ? 'success' : 'error'"
            variant="solid"
            :label="statusText(last.passed ? 'passed' : 'failed')"
            data-testid="flows-result-status"
          />
          <span class="text-xs text-muted">
            {{ t('flows.panel.result_meta', { when: format.date(new Date(last.startedAt), WHEN), seconds: format.decimal(last.durationMs / 1000, 1) }) }}
          </span>
          <UButton
            :icon="RECORDER_ICONS.flowReveal"
            size="sm"
            color="neutral"
            variant="ghost"
            class="ms-auto"
            :label="t('flows.panel.open_results')"
            data-testid="flows-open-results"
            @click="run('flows.open_results')"
          />
        </div>
        <p v-if="last.error" class="mt-1 text-sm text-error">{{ last.error }}</p>
        <ul class="mt-2 flex flex-col gap-2">
          <li
            v-for="view in last.views"
            :key="view.viewId"
            class="rounded-md border border-default p-2"
            :data-testid="`result-view-${view.viewId}`"
          >
            <div class="flex flex-wrap items-center gap-2">
              <UBadge
                :color="statusLook(view.status).color"
                :icon="statusLook(view.status).icon"
                variant="soft"
                :label="statusText(view.status)"
              />
              <span class="text-sm font-medium">{{ view.label }}</span>
              <span class="text-xs text-muted">{{ t('flows.panel.seconds', { seconds: format.decimal(view.durationMs / 1000, 1) }) }}</span>
            </div>
            <template v-if="view.error">
              <p v-if="failurePlace(view).step !== null" class="mt-1 text-xs">
                {{
                  failurePlace(view).line !== null
                    ? t('flows.panel.failed_at', { step: failurePlace(view).step, line: failurePlace(view).line })
                    : t('flows.panel.failed_step', { step: failurePlace(view).step })
                }}
              </p>
              <pre class="mt-1 overflow-auto text-xs whitespace-pre-wrap text-error">{{ view.error.message }}</pre>
            </template>
            <p v-if="view.screenshot" class="mt-1 text-xs text-muted">
              {{ t('flows.panel.screenshot', { file: view.screenshot }) }}
            </p>
            <p v-if="view.reason" class="mt-1 text-xs text-muted">{{ t('flows.panel.skipped_why', { reason: view.reason }) }}</p>
          </li>
        </ul>
      </section>
    </template>
  </div>
</template>
