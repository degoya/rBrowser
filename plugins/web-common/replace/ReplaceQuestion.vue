<script setup lang="ts">
// The question before something takes the place of unsaved edits (RB-096-08, RB-100-73;
// docs/design.md rule 17). Asked by the person's own click it takes the focus on the button that
// keeps the edits, which also scrolls it into view, and gives it back when answered, unless the
// answer moved it; asked by an event of the host (`takeFocus` off) it leaves the focus where it
// is. The texts are the plugin's own; `name` starts the ids of its elements. It lies outside
// panel-ui, whose sources are the app's shared panel runtime: each panel bundles it, so a plugin
// with it needs no newer rBrowser.
import { nextTick, onBeforeUnmount, onMounted } from 'vue';

const props = withDefaults(
  defineProps<{ title: string; description: string; replace: string; keep: string; name?: string; takeFocus?: boolean }>(),
  { name: 'draft', takeFocus: true },
);
const emit = defineEmits<{ answer: [yes: boolean] }>();
const before = document.activeElement;

onMounted(() => {
  if (props.takeFocus) void nextTick(() => document.getElementById(`${props.name}-keep`)?.focus());
});
onBeforeUnmount(() => {
  if (!props.takeFocus || !(before instanceof HTMLElement)) return;
  void nextTick(() => {
    const now = document.activeElement;
    if (before.isConnected && (now === null || now === document.body)) before.focus();
  });
});
</script>

<template>
  <UAlert :id="`${name}-question`" role="alertdialog" color="warning" variant="subtle" icon="i-lucide-triangle-alert" :title="title" :description="description">
    <template #actions>
      <UButton :id="`${name}-replace`" size="xs" :label="replace" @click="emit('answer', true)" />
      <UButton :id="`${name}-keep`" size="xs" color="neutral" variant="outline" :label="keep" @click="emit('answer', false)" />
    </template>
  </UAlert>
</template>
