<script setup lang="ts">
import { computed } from "vue";
import type { ShapeNode } from "@fsd/contract";
import { boundsOf } from "../../lib/canvas/hierarchy";
import type { PeerHold } from "../../lib/canvas/peerHolds";

const props = defineProps<{
  held: Map<string, PeerHold>;
  nodes: Map<string, ShapeNode>;
  scale: number;
}>();

/** Một khung có tên cho mỗi người, bao quanh những gì họ đang giữ. */
const frames = computed(() => {
  const byOwner = new Map<string, { hold: PeerHold; nodes: ShapeNode[] }>();
  for (const [id, hold] of props.held) {
    const node = props.nodes.get(id);
    if (!node) continue;
    const key = `${hold.name}|${hold.color}`;
    const entry = byOwner.get(key) ?? { hold, nodes: [] };
    entry.nodes.push(node);
    byOwner.set(key, entry);
  }
  const px = 1 / props.scale;
  return [...byOwner].map(([key, { hold, nodes }]) => {
    const { left, top, right, bottom } = boundsOf(nodes);
    return {
      key,
      rect: {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
        stroke: hold.color,
        strokeWidth: 2 * px,
        listening: false,
      },
      name: {
        x: left,
        y: top - 15 * px,
        text: hold.name,
        fontSize: 11 * px,
        fontStyle: "bold",
        fill: hold.color,
        listening: false,
      },
    };
  });
});
</script>

<template>
  <v-group :config="{ listening: false }">
    <template v-for="frame in frames" :key="frame.key">
      <v-rect :config="frame.rect" />
      <v-text :config="frame.name" />
    </template>
  </v-group>
</template>
