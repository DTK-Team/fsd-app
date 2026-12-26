<script setup lang="ts">
export interface FolderAvatarItem {
  initials: string;
  color: string;
}

withDefaults(
  defineProps<{
    variant: "personal" | "team";
    size?: "lg" | "sm";
  }>(),
  {
    size: "lg",
  }
);
</script>

<template>
  <div
    class="relative shrink-0 select-none"
    :class="size === 'lg' ? 'h-[126px] w-[162px]' : 'h-[54px] w-[70px]'"
    aria-hidden="true"
  >
    <!-- Back folder tab + body -->
    <div
      class="absolute inset-x-0 top-0 bottom-0"
      :class="size === 'lg' ? 'rounded-[14px]' : 'rounded-[9px]'"
    >
      <!-- Top-left tab ear -->
      <div
        class="absolute top-0 left-0"
        :class="[
          size === 'lg' ? 'h-[11px] w-14 rounded-t-[10px]' : 'h-[7px] w-7 rounded-t-[6px]',
          variant === 'team' ? 'bg-[#2563eb]' : 'bg-[#27272a]',
        ]"
      />
      <!-- Back body -->
      <div
        class="absolute inset-x-0 bottom-0"
        :class="[
          size === 'lg'
            ? 'top-2.5 rounded-tr-[14px] rounded-b-[14px]'
            : 'top-1.5 rounded-tr-[8px] rounded-b-[8px]',
          variant === 'team'
            ? 'bg-gradient-to-b from-[#2563eb] to-[#1d4ed8]'
            : 'bg-gradient-to-b from-[#27272a] to-[#18181b]',
        ]"
      />
    </div>

    <!-- Peeking wireframe sheet inside folder -->
    <div
      class="absolute bg-white shadow-xs"
      :class="
        size === 'lg'
          ? 'top-[18px] right-3 left-3 h-[56px] rounded-[8px] p-2.5'
          : 'top-[9px] right-1.5 left-1.5 h-[28px] rounded-[4px] p-1'
      "
    >
      <template v-if="variant === 'personal'">
        <div class="rounded-full bg-zinc-800" :class="size === 'lg' ? 'h-2 w-12' : 'h-1 w-6'" />
        <div
          class="rounded-full bg-zinc-200"
          :class="size === 'lg' ? 'mt-2 h-1.5 w-20' : 'mt-1 h-0.5 w-9'"
        />
        <div
          class="rounded-full bg-zinc-200"
          :class="size === 'lg' ? 'mt-1.5 h-1.5 w-14' : 'mt-0.5 h-0.5 w-6'"
        />
      </template>
      <template v-else>
        <div class="flex items-center justify-between gap-1">
          <div class="rounded bg-[#3b82f6]" :class="size === 'lg' ? 'h-3 w-9' : 'h-1.5 w-4'" />
          <div
            class="rounded-full border border-[#3b82f6]"
            :class="size === 'lg' ? 'h-3.5 w-3.5' : 'h-1.5 w-1.5'"
          />
          <div
            class="rotate-45 rounded-[1px] bg-amber-400"
            :class="size === 'lg' ? 'h-2.5 w-2.5' : 'h-1.5 w-1.5'"
          />
        </div>
      </template>
    </div>

    <!-- Front translucent glass flap -->
    <div
      class="absolute inset-x-0 bottom-0 flex items-end justify-end border-t border-white/25 backdrop-blur-[2px]"
      :class="[
        size === 'lg' ? 'h-[78px] rounded-[14px] px-3 pb-3' : 'h-[34px] rounded-[8px] px-1.5 pb-1',
        variant === 'team'
          ? 'bg-gradient-to-b from-[#60a5fa]/75 via-[#3b82f6]/90 to-[#2563eb]'
          : 'bg-gradient-to-b from-[#52525b]/70 via-[#27272a]/90 to-[#18181b]',
      ]"
    >
      <!-- Bottom-right pill -->
      <span
        class="rounded-full bg-white/20 font-medium text-white/95"
        :class="size === 'lg' ? 'px-2.5 py-0.5 text-[9.5px]' : 'px-1.5 py-px text-[6.5px]'"
      >
        {{ variant === "team" ? "Shared" : "Private" }}
      </span>
    </div>
  </div>
</template>
