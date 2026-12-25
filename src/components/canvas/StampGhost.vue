<script setup lang="ts">
import type { Ref } from "vue";
import type { StampGhost } from "../../composables/useStampTool";
import ConnectorView from "./ConnectorView.vue";
import NodeView from "./NodeView.vue";

// Nhận cả ref: chỉ component này vẽ lại khi rê chuột, không kéo theo toàn bộ canvas.
defineProps<{ ghost: Readonly<Ref<StampGhost | null>> }>();
</script>

<template>
  <v-group v-if="ghost.value" :config="ghost.value.config">
    <template v-for="part in ghost.value.parts" :key="part.node.id">
      <ConnectorView
        v-if="part.geometry"
        :node="part.node"
        :geometry="part.geometry"
        :draggable="false"
      />
      <NodeView v-else :node="part.node" :draggable="false" />
    </template>
  </v-group>
</template>
