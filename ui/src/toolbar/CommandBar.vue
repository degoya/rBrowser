<script setup lang="ts">
// The frame of every bar over the toolbar strip (RB-100-48): it covers the strip in the shell
// view - never a page, and no popover below the strip, which the view would clip - in the
// strip's height and colours, scrolls sideways when the window is narrow, and turns Escape
// anywhere inside it into one `escape` event (design.md section 7: Esc closes the topmost
// layer). Its attributes and listeners (role, name, `@submit`, `@focusout`) go to the element;
// `as` makes it the form a bar with a submit is. A passive bar (the which-key overlay) takes no
// clicks, no focus and no Escape. The opening, the focus and its return are `useCommandBar`.
// Nuxt UI has no strip component: the frame is a plain element, the controls in it are Nuxt UI.
import { computed, ref } from 'vue';

const props = withDefaults(defineProps<{ as?: 'div' | 'form'; passive?: boolean }>(), {
  as: 'div',
  passive: false,
});
const emit = defineEmits<{ escape: [] }>();

const el = ref<HTMLElement | null>(null);
const classes = computed(() => [
  'fixed inset-x-0 top-0 z-50 flex h-11 items-center border-b border-default bg-elevated px-3 text-sm text-default',
  props.passive ? 'pointer-events-none gap-3 overflow-hidden' : 'gap-2 overflow-x-auto',
]);

function onKeydown(event: KeyboardEvent): void {
  if (props.passive || event.key !== 'Escape') {
    return;
  }
  event.preventDefault();
  emit('escape');
}

defineExpose({ el });
</script>

<template>
  <component :is="as" ref="el" :class="classes" @keydown="onKeydown">
    <slot />
  </component>
</template>
