import "./fonts";
import "./styles.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { applyLocale } from "./lib/locale";

applyLocale();
const target = document.getElementById("app");
if (!target) throw new Error("missing #app");
export default mount(App, { target });
