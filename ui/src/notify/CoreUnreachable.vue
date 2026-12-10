<script setup lang="ts">
// The state of a shell page without the core (RB-100-20, `coreUnreachable.ts`): a Nuxt UI
// `UAlert` over the top of the page. In a strip page (toolbar, status bar) its first line, the
// title, is what shows; it says what failed, the description what to do.
import { useI18n } from 'vue-i18n';
import UAlert from '@nuxt/ui/components/Alert.vue';
import { ICONS } from '../icons';

const { t } = useI18n();
</script>

<template>
  <div class="fixed inset-x-0 top-0 z-50">
    <UAlert
      role="alert"
      color="error"
      variant="solid"
      :icon="ICONS.coreUnreachable"
      :title="t('shell.core_unreachable.title')"
      :description="t('shell.core_unreachable.description')"
      data-testid="core-unreachable"
    />
  </div>
</template>
