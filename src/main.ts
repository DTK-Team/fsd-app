import { createApp } from "vue";
import "./styles/tokens.css";
import App from "./App.vue";
import { ICON_FONT_FAMILY, ICONS } from "./lib/canvas/blocks/icons";
import { installPointerDnd } from "./lib/pointerDnd";

// Chỉ trong app Tauri: trên trình duyệt thường, kéo thả HTML5 chạy sẵn.
if ("__TAURI_INTERNALS__" in window) installPointerDnd();

const mountApp = () => createApp(App).mount("#app");

// Konva đo chữ một lần lúc tạo khối nên font icon phải sẵn sàng trước khi mở board.
document.fonts
  .load(`16px "${ICON_FONT_FAMILY}"`, ICONS.star.glyph)
  .catch((err: unknown) => console.error("Không tải được font icon:", err))
  .finally(mountApp);
