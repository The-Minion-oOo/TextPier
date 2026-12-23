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
// The menu label ends with an ellipsis. Here it is a heading.
const findHeading = document.querySelector("#find-hint h3");
findHeading.textContent = findHeading.textContent.replace(/…$/, "");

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
  document.getElementById("previews-locked").hidden = state.previews_available;
  document.getElementById("mica-row").hidden = !state.mica_available;
  document.getElementById("find-hint").hidden = !state.find_available;
  document.querySelector("[data-setting=hello]").disabled = !state.hello_available;
  document.getElementById("hello-hint").textContent = state.hello_hint;
  document.querySelector("[data-setting=start-at-login]").disabled = state.start_at_login === null;
  document.getElementById("portable-warning").hidden = !initial.portable;
  renderMutes(state.muted);
  action("remove-second").disabled = !state.has_second_profile;
  document.getElementById("troubleshooting").hidden = !state.clear_main_cache && !state.clear_second_cache;
  document.querySelector("[data-account=main]").hidden = !state.clear_main_cache;
  document.querySelector("[data-account=second]").hidden = !state.clear_second_cache;

  const pause = document.getElementById("paused");
  pause.hidden = !state.paused_until;
  pause.textContent = state.paused_until ?? "";
}

const mutedList = document.getElementById("muted-list");

function renderMutes(items) {
  document.getElementById("muted-none").hidden = items.length > 0;
  action("unmute-all").disabled = items.length === 0;
  const focused = mutedList.contains(document.activeElement) ? document.activeElement.dataset.tag : null;
  mutedList.replaceChildren();
  let nextFocus;
  for (const { tag, title, ends } of items) {
    const item = document.createElement("li");
    const description = document.createElement("div");
    const sender = document.createElement("div");
    sender.textContent = title;
    const end = document.createElement("small");
    end.textContent = ends;
    description.append(sender, end);
    const unmute = document.createElement("button");
    unmute.type = "button";
    unmute.textContent = initial.strings.unmute;
    unmute.dataset.tag = tag;
    unmute.setAttribute("aria-label", initial.strings.unmute_sender.replace("{sender}", () => title));
    unmute.addEventListener("click", () => {
      window.location.href = scheme + "unmute/" + tag;
    });
    if (tag === focused) nextFocus = unmute;
    item.append(description, unmute);
    mutedList.append(item);
  }
  if (focused) (nextFocus ?? mutedList.querySelector("button") ?? document.getElementById("muted-heading")).focus();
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
