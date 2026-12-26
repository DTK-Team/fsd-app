<script setup lang="ts">
import { Toaster } from "vue-sonner";
import { AlertCircle, AlertTriangle, Check, Info, Loader2, X } from "lucide-vue-next";
import { useTheme } from "../../composables/useTheme";

const { theme } = useTheme();
</script>

<template>
  <Toaster
    class="fsd-toaster"
    :theme="theme"
    position="bottom-right"
    :visible-toasts="4"
    :gap="8"
    :offset="{ bottom: 44, right: 16 }"
    :mobile-offset="{ bottom: 16, right: 12, left: 12 }"
    close-button
    close-button-position="top-right"
    container-aria-label="Thông báo ứng dụng"
    :toast-options="{
      closeButtonAriaLabel: 'Đóng thông báo',
    }"
  >
    <template #success-icon>
      <span class="fsd-toast-badge fsd-toast-badge--success" aria-hidden="true">
        <Check class="h-3.5 w-3.5" :stroke-width="2.4" />
      </span>
    </template>
    <template #info-icon>
      <span class="fsd-toast-badge fsd-toast-badge--info" aria-hidden="true">
        <Info class="h-3.5 w-3.5" :stroke-width="2.2" />
      </span>
    </template>
    <template #warning-icon>
      <span class="fsd-toast-badge fsd-toast-badge--warning" aria-hidden="true">
        <AlertTriangle class="h-3.5 w-3.5" :stroke-width="2.2" />
      </span>
    </template>
    <template #error-icon>
      <span class="fsd-toast-badge fsd-toast-badge--error" aria-hidden="true">
        <AlertCircle class="h-3.5 w-3.5" :stroke-width="2.2" />
      </span>
    </template>
    <template #loading-icon>
      <span class="fsd-toast-badge fsd-toast-badge--loading" aria-hidden="true">
        <Loader2 class="h-3.5 w-3.5 animate-spin" :stroke-width="2.2" />
      </span>
    </template>
    <template #close-icon>
      <X class="h-3.5 w-3.5" :stroke-width="2" />
    </template>
  </Toaster>
</template>
