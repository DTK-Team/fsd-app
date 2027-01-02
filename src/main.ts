import { createApp } from "vue";
import "@fontsource/be-vietnam-pro/400.css";
import "@fontsource/be-vietnam-pro/400-italic.css";
import "@fontsource/be-vietnam-pro/700.css";
import "@fontsource/be-vietnam-pro/700-italic.css";
import "@fontsource/roboto/400.css";
import "@fontsource/roboto/400-italic.css";
import "@fontsource/roboto/700.css";
import "@fontsource/roboto/700-italic.css";
import "@fontsource/plus-jakarta-sans/400.css";
import "@fontsource/plus-jakarta-sans/400-italic.css";
import "@fontsource/plus-jakarta-sans/700.css";
import "@fontsource/plus-jakarta-sans/700-italic.css";
import "@fontsource/merriweather/400.css";
import "@fontsource/merriweather/400-italic.css";
import "@fontsource/merriweather/700.css";
import "@fontsource/merriweather/700-italic.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/400-italic.css";
import "@fontsource/jetbrains-mono/700.css";
import "@fontsource/jetbrains-mono/700-italic.css";
import "@fontsource/patrick-hand/400.css";
import "./styles/tokens.css";
import App from "./App.vue";
import { ICON_FONT_FAMILY, ICONS } from "./lib/canvas/blocks/icons";
import { installPointerDnd } from "./lib/pointerDnd";

// Chỉ trong app Tauri: trên trình duyệt thường, kéo thả HTML5 chạy sẵn.
if ("__TAURI_INTERNALS__" in window) installPointerDnd();

// Chặn menu chuột phải mặc định của WebView ở vùng UI chung; giữ nguyên trong ô nhập liệu để Copy/Paste.
window.addEventListener("contextmenu", (event) => {
  const el =
    event.target instanceof Element ? event.target : (event.target as Node | null)?.parentElement;
  if (el?.closest('input, textarea, [contenteditable="true"]')) return;
  event.preventDefault();
});

const BUNDLED_CANVAS_FONTS = [
  "Be Vietnam Pro",
  "Roboto",
  "Plus Jakarta Sans",
  "Merriweather",
  "JetBrains Mono",
  "Patrick Hand",
] as const;

const mountApp = () => {
  createApp(App).mount("#app");
  // Tải trước font nền (không chặn khởi động) để Konva vẽ đúng font ngay lần đầu chọn/mở board.
  for (const family of BUNDLED_CANVAS_FONTS) {
    void document.fonts.load(`16px "${family}"`).catch(() => {});
  }
};

// Konva đo chữ một lần lúc tạo khối nên font icon phải sẵn sàng trước khi mở board.
document.fonts
  .load(`16px "${ICON_FONT_FAMILY}"`, ICONS.star.glyph)
  .catch((err: unknown) => console.error("Không tải được font icon:", err))
  .finally(mountApp);
