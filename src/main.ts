import { createApp } from "vue";
import VueKonva from "vue-konva";
import "vue-sonner/style.css";
import "./styles/tokens.css";
import App from "./App.vue";
createApp(App).use(VueKonva).mount("#app");
