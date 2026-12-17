import { mount } from "svelte";
import "./shared/theme.css";
import Settings from "./settings/Settings.svelte";

mount(Settings, { target: document.getElementById("app")! });
