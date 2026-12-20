import { ref } from "vue";
import type { ShapeStyle } from "@drawteam/contract";

const copiedStyle = ref<ShapeStyle | null>(null);

export function useStyleClipboard() {
  function copyStyle(style: ShapeStyle): void {
    copiedStyle.value = { ...style };
  }

  return {
    copiedStyle,
    copyStyle,
  };
}
