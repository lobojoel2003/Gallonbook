import "./app.css";
import { mount } from "svelte";
import App from "./App.svelte";
import { captureToken } from "./lib/api";

captureToken();

const target = document.getElementById("app");
if (!target) throw new Error("missing #app");

export default mount(App, { target });
