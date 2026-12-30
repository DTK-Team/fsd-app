<script setup lang="ts">
import { computed, ref, type Component } from "vue";
import {
  AppWindow,
  AppWindowMac,
  Car,
  Ellipsis,
  Monitor,
  Smartphone,
  SquareDashed,
  Tablet,
  Tv,
  Watch,
} from "lucide-vue-next";
import { useLocale } from "../../composables/useLocale";
import { DEVICES, PENDING_SIZE, type DeviceId } from "../../lib/canvas/device";

const props = defineProps<{
  /** Khung của frame trên màn hình (px trong vùng canvas). */
  box: { left: number; top: number; width: number; height: number };
}>();
/** `null` là khung trơn, không vẽ vỏ máy. */
const emit = defineEmits<{ (e: "choose", id: DeviceId | null): void }>();
const { t } = useLocale();

const ICONS: Record<DeviceId, Component> = {
  browser: Monitor,
  phone: Smartphone,
  watch: Watch,
  tablet: Tablet,
  mac: AppWindowMac,
  windows: AppWindow,
  car: Car,
  tv: Tv,
};
const MAIN: readonly DeviceId[] = ["browser", "phone", "watch"];
const primary = DEVICES.filter((device) => MAIN.includes(device.id));
const others = DEVICES.filter((device) => !MAIN.includes(device.id));
const expanded = ref(false);
/** TV vẽ cả chân đế; con số người dùng quan tâm là cỡ màn hình. */
const sizeLabel = (device: (typeof DEVICES)[number]) =>
  `${device.width} × ${device.id === "tv" ? 720 : device.height}`;

/** Dưới mức này chữ không đọc nổi, chỉ để lại khung trống. */
const MIN_SCALE = 0.3;
/** Bảng thu phóng cùng frame. */
const scale = computed(() =>
  Math.min(props.box.width / PENDING_SIZE.width, props.box.height / PENDING_SIZE.height)
);
const style = computed(() => ({
  left: `${props.box.left + props.box.width / 2}px`,
  top: `${props.box.top + props.box.height / 2}px`,
  width: `${PENDING_SIZE.width}px`,
  transform: `translate(-50%, -50%) scale(${scale.value})`,
}));

const CARD =
  "pointer-events-auto flex w-24 cursor-pointer flex-col items-center gap-1.5 rounded-xl border border-[var(--border-default)] bg-[var(--bg-app)] py-3 transition hover:border-[var(--accent-primary)] hover:bg-[var(--accent-soft)] focus-visible:border-[var(--accent-primary)] focus-visible:outline-none";
</script>

<template>
  <!-- Khoảng trống không bắt chuột, để vẫn chọn và kéo được frame bên dưới. -->
  <div
    v-if="scale >= MIN_SCALE"
    role="group"
    :aria-label="t('frame.chooseLayout')"
    class="pointer-events-none absolute z-[5] text-[var(--text-primary)]"
    :style="style"
  >
    <p class="mb-3 text-center text-sm font-medium text-[var(--text-secondary)]">
      {{ t("frame.chooseLayout") }}
    </p>
    <div class="flex justify-center gap-2">
      <button
        v-for="device in primary"
        :key="device.id"
        type="button"
        :class="CARD"
        @mousedown.prevent
        @click="emit('choose', device.id)"
      >
        <component :is="ICONS[device.id]" class="h-6 w-6" />
        <span class="text-sm font-semibold">{{ device.label }}</span>
        <span class="text-[11px] text-[var(--text-secondary)]">{{ sizeLabel(device) }}</span>
      </button>
      <button type="button" :class="CARD" @mousedown.prevent @click="emit('choose', null)">
        <SquareDashed class="h-6 w-6" />
        <span class="text-sm font-semibold">{{ t("frame.none") }}</span>
        <span class="text-[11px] text-[var(--text-secondary)]">{{ t("frame.anySize") }}</span>
      </button>
      <div class="relative">
        <button
          type="button"
          :class="CARD"
          :aria-expanded="expanded"
          @mousedown.prevent
          @click="expanded = !expanded"
        >
          <Ellipsis class="h-6 w-6" />
          <span class="text-sm font-semibold">{{ t("frame.more") }}</span>
          <span class="text-[11px] text-[var(--text-secondary)]">{{ t("frame.allDevices") }}</span>
        </button>
        <div
          v-if="expanded"
          class="pointer-events-auto absolute top-full right-0 mt-1 w-56 rounded-lg border border-[var(--border-default)] bg-[var(--bg-elevated)] p-1 shadow-lg"
        >
          <button
            v-for="device in others"
            :key="device.id"
            type="button"
            class="flex w-full cursor-pointer items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-sm hover:bg-[var(--bg-canvas)]"
            @mousedown.prevent
            @click="emit('choose', device.id)"
          >
            <component :is="ICONS[device.id]" class="h-4 w-4 shrink-0" />
            <span class="font-medium">{{ device.label }}</span>
            <span class="ml-auto text-[11px] text-[var(--text-secondary)]">{{
              sizeLabel(device)
            }}</span>
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
