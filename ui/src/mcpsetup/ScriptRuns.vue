<script setup lang="ts">
// The last script runs of MCP code mode under "Check connection" (RB-110-21 criterion 8,
// RB-100-69): each `script_run` or saved `script_<name>` as one entry - the tool, when, how long,
// OK or its failure's code, how many inner calls - that opens to its inner calls, each with its
// tool, duration and OK or code. Nothing else reaches the shell: no arguments, answers or
// messages. A `UAccordion`, newest first, as the core keeps them.
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import UAccordion from '@nuxt/ui/components/Accordion.vue';
import UBadge from '@nuxt/ui/components/Badge.vue';
import type { McpScriptRun } from '../ipc/protocol';

const props = defineProps<{ runs: McpScriptRun[] }>();
const { t } = useI18n();

const OK = 'ok';
/** The runs open, by their place. */
const open = ref<string[]>([]);
const items = computed(() => props.runs.map((run, index) => ({ value: String(index), run })));

function callCount(run: McpScriptRun): number {
  return (run.calls?.length ?? 0) + (run.more ?? 0);
}
</script>

<template>
  <section class="flex flex-col gap-1" :aria-label="t('mcp.setup.runs.label')" data-testid="mcp-script-runs">
    <h3 class="text-sm font-semibold text-highlighted">{{ t('mcp.setup.runs.title') }}</h3>
    <UAccordion
      v-model="open"
      type="multiple"
      :items="items"
      :ui="{ trigger: 'gap-2 py-1 text-sm font-normal', label: 'min-w-0 flex-1', trailingIcon: 'size-4', body: 'pb-2 pt-0 text-sm' }"
    >
      <template #default="{ item }">
        <span class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1" data-testid="mcp-script-run" :data-tool="item.run.tool">
          <code class="truncate text-xs">{{ item.run.tool }}</code>
          <UBadge
            :color="item.run.outcome === OK ? 'success' : 'error'"
            variant="subtle"
            size="sm"
            :label="item.run.outcome === OK ? t('mcp.setup.runs.ok') : t('mcp.setup.runs.failed')"
          />
          <code v-if="item.run.outcome !== OK" class="text-xs text-error" data-testid="mcp-script-run-code">{{ item.run.outcome }}</code>
          <span class="text-xs text-muted tabular-nums">{{ t('mcp.setup.runs.duration', { ms: item.run.durationMs }) }}</span>
          <span class="text-xs text-muted tabular-nums">{{ t('mcp.setup.runs.ago', { seconds: item.run.agoSecs }) }}</span>
          <span class="text-xs text-muted">{{ t('mcp.setup.runs.calls', { count: callCount(item.run) }) }}</span>
        </span>
      </template>
      <template #body="{ item }">
        <p v-if="callCount(item.run) === 0" class="pl-6 text-xs text-muted">{{ t('mcp.setup.runs.none') }}</p>
        <ul v-else class="flex flex-col gap-0.5 pl-6" data-testid="mcp-script-calls">
          <li
            v-for="(call, index) in item.run.calls ?? []"
            :key="`${index}-${call.tool}`"
            class="flex flex-wrap items-center gap-x-2 text-xs"
            data-testid="mcp-script-call"
            :data-outcome="call.outcome"
          >
            <code>{{ call.tool }}</code>
            <span class="text-muted tabular-nums">{{ t('mcp.setup.runs.duration', { ms: call.durationMs }) }}</span>
            <span v-if="call.outcome === OK" class="text-success">{{ t('mcp.setup.runs.ok') }}</span>
            <code v-else class="text-error">{{ call.outcome }}</code>
          </li>
          <li v-if="(item.run.more ?? 0) > 0" class="text-xs text-muted">{{ t('mcp.setup.runs.more', { count: item.run.more ?? 0 }) }}</li>
        </ul>
      </template>
    </UAccordion>
  </section>
</template>
