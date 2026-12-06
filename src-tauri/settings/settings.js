"use strict";

const initial = window.textPierSettings;
const scheme = "textpier-settings://";
const fields = document.querySelectorAll("[data-setting]");
const action = (name) => document.querySelector('[data-action="' + name + '"]');
const stateKey = (key) => key.replaceAll("-", "_");
let state = initial.state;

document.documentElement.lang = initial.lang;
document.title = initial.strings.settings_title;
for (const element of document.querySelectorAll("[data-label]")) {
  element.textContent = initial.strings[element.dataset.label];
}

function render(next) {
  if (!next) return;
  state = next;
  for (const field of fields) {
    const value = state[stateKey(field.dataset.setting)];
    if (field.type === "checkbox") {
      field.checked = value === true;
    } else {
      field.value = value ?? "off";
    }
  }

  document.querySelector("[data-setting=previews]").disabled = !state.previews_available;
  document.getElementById("mica-row").hidden = !state.mica_available;
  document.querySelector("[data-setting=hello]").disabled = !state.hello_available;
  document.getElementById("hello-hint").textContent = state.hello_hint;
  document.getElementById("muted").textContent = state.muted_label;
  document.querySelector("[data-setting=start-at-login]").disabled = state.start_at_login === null;
  document.getElementById("portable-warning").hidden = !initial.portable;
  action("unmute-all").disabled = state.muted_count === 0;
  action("remove-second").disabled = !state.has_second_profile;

  const pause = document.getElementById("paused");
  pause.hidden = !state.paused_until;
  pause.textContent = state.paused_until ?? "";
}

for (const field of fields) {
  const key = field.dataset.setting;
  if (field.tagName === "SELECT") {
    for (const [value, label] of initial.choices[stateKey(key)]) {
      field.add(new Option(label, value));
    }
  }
  field.addEventListener("change", () => {
    const value = field.type === "checkbox" ? (field.checked ? "on" : "off") : field.value;
    render(state);
    window.location.href = scheme + "set/" + key + "/" + value;
  });
}

for (const button of document.querySelectorAll("[data-action]")) {
  button.addEventListener("click", () => {
    window.location.href = scheme + button.dataset.action;
  });
}

Object.defineProperty(window, "textPierSettingsRender", { value: render });
render(initial.state);
