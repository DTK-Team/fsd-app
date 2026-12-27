<script setup lang="ts">
import { Toaster } from "vue-sonner";
import { AlertCircle, AlertTriangle, Check, Info, Loader2, X } from "lucide-vue-next";

withDefaults(
  defineProps<{
    offsetBottom?: number;
  }>(),
  {
    offsetBottom: 24,
  }
);
</script>

<template>
  <Toaster
    class="fsd-toaster"
    theme="light"
    position="bottom-center"
    :visible-toasts="3"
    :gap="8"
    :offset="{ bottom: offsetBottom }"
    :mobile-offset="{ bottom: 16, right: 12, left: 12 }"
    close-button-position="top-right"
    container-aria-label="Thông báo ứng dụng"
    :toast-options="{
      closeButtonAriaLabel: 'Đóng thông báo',
    }"
  >
    <template #success-icon>
      <span class="fsd-toast-badge fsd-toast-badge--success" aria-hidden="true">
        <Check class="h-3 w-3" :stroke-width="3" />
      </span>
    </template>
    <template #info-icon>
      <span class="fsd-toast-badge fsd-toast-badge--info" aria-hidden="true">
        <Info class="h-3 w-3" :stroke-width="2.6" />
      </span>
    </template>
    <template #warning-icon>
      <span class="fsd-toast-badge fsd-toast-badge--warning" aria-hidden="true">
        <AlertTriangle class="h-3 w-3" :stroke-width="2.6" />
      </span>
    </template>
    <template #error-icon>
      <span class="fsd-toast-badge fsd-toast-badge--error" aria-hidden="true">
        <AlertCircle class="h-3 w-3" :stroke-width="2.6" />
      </span>
    </template>
    <template #loading-icon>
      <span class="fsd-toast-badge fsd-toast-badge--loading" aria-hidden="true">
        <Loader2 class="h-3.5 w-3.5 animate-spin" :stroke-width="2.2" />
      </span>
    </template>
    <template #close-icon>
      <X class="h-3 w-3" :stroke-width="2.2" />
    </template>
  </Toaster>
</template>
