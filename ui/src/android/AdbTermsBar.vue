<script setup lang="ts">
// Google's terms before the adb download (RB-099-13): `tools.adb.install` without the acceptance
// (the devices menu's "Download adb", the error toast's download button, `Leader X S`, the
// command palette) reaches the shell as `uiCommand` with what would be downloaded and the page of
// Google's terms (`adbTerms.ts`), and this bar covers the toolbar strip with it: the text, "Read
// the terms" (an `ExternalLink`, opened where `ui.openLinksIn` says), "Accept and download" - the
// only way the download starts - and Cancel. Escape and Cancel send nothing. The bar takes the
// focus itself, not a button, so a stray Enter accepts nothing; closed, the focus goes back to
// its opener (`useCommandBar.ts`). Mounted in `App.vue`.
import { computed, ref, useId } from 'vue';
import { useI18n } from 'vue-i18n';
import UButton from '@nuxt/ui/components/Button.vue';
import ExternalLink from '../links/ExternalLink.vue';
import { ADB_INSTALL } from '../menu/devicesMenu';
import { useShell } from '../state/shell';
import CommandBar from '../toolbar/CommandBar.vue';
import { useCommandBar } from '../toolbar/useCommandBar';
import type { Subscribe } from '../whichkey/whichkey';
import { acceptance, adbTermsOf, type AdbTerms } from './adbTerms';

const props = withDefaults(defineProps<{ subscribe?: Subscribe }>(), { subscribe: undefined });
const shell = useShell();
const { t } = useI18n();
const id = useId();

const terms = ref<AdbTerms | null>(null);
const bar = ref<InstanceType<typeof CommandBar> | null>(null);
const text = computed(() => {
  const open = terms.value;
  return open === null
    ? ''
    : t('engines.android.terms.textLicense', { version: open.version, size: open.size, from: open.from, license: open.license });
});

const strip = useCommandBar(props.subscribe, (message) => {
  if (message.type !== 'uiCommand' || message.id !== ADB_INSTALL) {
    return;
  }
  const question = adbTermsOf(message.args);
  if (question === null) {
    return;
  }
  terms.value = question;
  strip.capture(() => bar.value?.el?.focus());
});

function close(): void {
  terms.value = null;
  strip.release();
}

function accept(): void {
  // A refusal of the core reaches the status bar; the terms were accepted either way.
  void shell.send(acceptance());
  close();
}
</script>

<template>
  <CommandBar
    v-if="terms !== null"
    ref="bar"
    role="alertdialog"
    :aria-label="t('engines.android.terms.label')"
    :aria-describedby="`${id}-text`"
    data-testid="adb-terms"
    tabindex="-1"
    @escape="close"
  >
    <span :id="`${id}-text`" class="min-w-0 flex-1 truncate" :title="text" data-testid="adb-terms-text">{{ text }}</span>
    <ExternalLink :href="terms.terms" class="shrink-0 text-primary underline" data-testid="adb-terms-link">
      {{ t('engines.android.terms.link') }}
    </ExternalLink>
    <UButton size="sm" class="shrink-0" data-testid="adb-terms-accept" @click="accept">
      {{ t('engines.android.terms.accept') }}
    </UButton>
    <UButton size="sm" color="neutral" variant="ghost" class="shrink-0" data-testid="adb-terms-cancel" @click="close">
      {{ t('engines.android.terms.cancel') }}
    </UButton>
  </CommandBar>
</template>
