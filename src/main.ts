import { createApp } from "vue";
import VueKonva from "vue-konva";
import "vue-sonner/style.css";
import "./styles/tokens.css";
import App from "./App.vue";
import { ICON_FONT_FAMILY, ICONS } from "./lib/canvas/blocks/icons";

const mountApp = () => createApp(App).use(VueKonva).mount("#app");

// Konva đo chữ một lần lúc tạo khối nên font icon phải sẵn sàng trước khi mở board.
document.fonts
  .load(`16px "${ICON_FONT_FAMILY}"`, ICONS.star.glyph)
  .catch((err: unknown) => console.error("Không tải được font icon:", err))
  .finally(mountApp);
