<script setup lang="ts">
defineProps<{
  kind: "space" | "space-open" | "board";
}>();
</script>

<template>
  <!-- Native 1:1 18px duotone monochrome folder mark aligned for sharp rendering at 1x/2x -->
  <svg
    v-if="kind === 'space'"
    viewBox="0 0 18 18"
    width="18"
    height="18"
    fill="none"
    aria-hidden="true"
    class="workspace-glyph"
  >
    <path
      d="M2 5.25C2 4.2835 2.7835 3.5 3.75 3.5H6.72C7.22 3.5 7.7 3.71 8.03 4.09L8.92 5.1H14.25C15.2165 5.1 16 5.8835 16 6.85V13.25C16 14.2165 15.2165 15 14.25 15H3.75C2.7835 15 2 14.2165 2 13.25V5.25Z"
      fill="currentColor"
      fill-opacity="0.14"
      stroke="currentColor"
      stroke-width="1.25"
      stroke-linejoin="round"
    />
    <path
      d="M2 7.25H16"
      stroke="currentColor"
      stroke-width="1.2"
      stroke-opacity="0.38"
      stroke-linecap="round"
    />
  </svg>

  <svg
    v-else-if="kind === 'space-open'"
    viewBox="0 0 18 18"
    width="18"
    height="18"
    fill="none"
    aria-hidden="true"
    class="workspace-glyph"
  >
    <path
      d="M2.25 13.5V5.25C2.25 4.2835 3.0335 3.5 4 3.5H6.8C7.3 3.5 7.77 3.71 8.1 4.08L8.96 5.05H13.75C14.7165 5.05 15.5 5.8335 15.5 6.8V7.25"
      fill="currentColor"
      fill-opacity="0.14"
      stroke="currentColor"
      stroke-width="1.25"
      stroke-linecap="round"
      stroke-linejoin="round"
    />
    <path
      d="M2.15 13.4L3.02 8.2C3.13 7.54 3.7 7.05 4.38 7.05H14.95C15.81 7.05 16.46 7.83 16.31 8.68L15.46 13.48C15.33 14.21 14.69 14.75 13.94 14.75H3.55C2.73 14.75 2.04 14.08 2.15 13.4Z"
      fill="currentColor"
      fill-opacity="0.08"
      stroke="currentColor"
      stroke-width="1.25"
      stroke-linejoin="round"
    />
  </svg>

  <!-- Native 1:1 16px wireframe artboard mark matching FSD's canvas preview language -->
  <svg
    v-else
    viewBox="0 0 16 16"
    width="16"
    height="16"
    fill="none"
    aria-hidden="true"
    class="workspace-glyph"
  >
    <rect
      x="2"
      y="2"
      width="12"
      height="12"
      rx="2.5"
      fill="currentColor"
      fill-opacity="0.06"
      stroke="currentColor"
      stroke-width="1.25"
    />
    <path d="M2.5 5.75H13.5" stroke="currentColor" stroke-width="1.15" stroke-opacity="0.45" />
    <rect
      x="4.25"
      y="7.75"
      width="4.25"
      height="4"
      rx="0.85"
      fill="currentColor"
      fill-opacity="0.28"
    />
    <rect
      x="9.75"
      y="7.75"
      width="2.1"
      height="1.6"
      rx="0.5"
      fill="currentColor"
      fill-opacity="0.28"
    />
    <rect
      x="9.75"
      y="10.15"
      width="2.1"
      height="1.6"
      rx="0.5"
      fill="currentColor"
      fill-opacity="0.2"
    />
  </svg>
</template>

<style scoped>
.workspace-glyph {
  display: block;
  flex-shrink: 0;
}
</style>
