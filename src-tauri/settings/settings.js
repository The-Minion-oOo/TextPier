"use strict";

const initial = window.textPierSettings;
const { strings } = initial;
const scheme = "textpier-settings://";
const all = (selector) => document.querySelectorAll(selector);
const byId = (id) => document.getElementById(id);
const fields = all("[data-setting]");
const stateKey = (key) => key.replaceAll("-", "_");
const fill = (text, name, value) => text.replace("{" + name + "}", () => value);
const send = (action) => { window.location.href = scheme + action; };
let state = initial.state;

document.documentElement.lang = initial.lang;
document.title = strings.settings_title;
document.querySelector("[role=tablist]").setAttribute("aria-label", strings.settings_title);
for (const element of all("[data-label]")) {
  element.textContent = strings[element.dataset.label];
}
for (const element of all("[data-version]")) element.textContent = initial.version;
byId("release-notes").href = initial.release_url;
// The menu label ends with an ellipsis. Here it is a heading.
const findHeading = document.querySelector("#find-hint h2");
findHeading.textContent = findHeading.textContent.replace(/…$/, "");

const tabs = [...all("[role=tab]")];

// A tray request can select About and focus Settings together.
let refreshTimer;
function requestDetails() {
  clearTimeout(refreshTimer);
  if (initial.live && !byId("about").hidden) {
    refreshTimer = setTimeout(() => send("refresh-details"), 60);
  }
}
window.addEventListener("focus", requestDetails);

function openPage(id, focus) {
  if (!tabs.some((tab) => tab.getAttribute("aria-controls") === id)) return;
  for (const tab of tabs) {
    const selected = tab.getAttribute("aria-controls") === id;
    tab.setAttribute("aria-selected", selected);
    tab.tabIndex = selected ? 0 : -1;
    byId(tab.getAttribute("aria-controls")).hidden = !selected;
    if (selected && focus) tab.focus();
  }
  document.querySelector("main").scrollTop = 0;
  requestDetails();
}

for (const [index, tab] of tabs.entries()) {
  tab.addEventListener("click", () => openPage(tab.getAttribute("aria-controls")));
  tab.addEventListener("keydown", (event) => {
    const next = { ArrowRight: index + 1, ArrowLeft: index - 1, Home: 0, End: -1 }[event.key];
    if (next === undefined) return;
    event.preventDefault();
    openPage(tabs.at(next % tabs.length).getAttribute("aria-controls"), true);
  });
}
byId("show-all-mutes").addEventListener("click", () => {
  openPage("notifications");
  byId("muted-heading").focus();
});

function render(next) {
  if (!next) return;
  state = next;
  const warning = byId("save-warning");
  const message = state.read_only ? strings.settings_unreadable
    : state.unsaved ? strings.settings_unsaved : "";
  warning.hidden = !message;
  const alert = warning.querySelector("span");
  if (alert.textContent !== message) alert.textContent = message;
  warning.querySelector("button").hidden = !state.unsaved;
  for (const field of fields) {
    const value = state[stateKey(field.dataset.setting)];
    if (field.type === "checkbox") {
      field.checked = value === true;
    } else {
      field.value = value ?? "off";
    }
  }
  const disable = (key, disabled) => {
    for (const field of all("[data-setting=" + key + "]")) field.disabled = disabled;
  };
  disable("previews", !state.previews_available);
  disable("hello", !state.hello_available);
  disable("start-at-login", state.start_at_login === null);
  for (const note of all("[data-previews-locked]")) note.hidden = state.previews_available;
  for (const note of all("[data-hello-hint]")) note.textContent = state.hello_hint;
  for (const note of all("[data-portable]")) note.hidden = !initial.portable;
  byId("mica-row").hidden = !state.mica_available;
  byId("find-hint").hidden = !state.find_available;

  const [main, second] = state.unread;
  const total = main + second;
  byId("unread-summary").textContent = total === 0 ? strings.unread_none
    : total === 1 ? strings.unread_one
    : fill(strings.unread_messages, "count", total);
  byId("unread-main-label").textContent = state.second_account ? strings.count_unread_main : strings.count_unread;
  byId("unread-main").textContent = main;
  byId("unread-second").textContent = second;
  byId("unread-second-cell").hidden = !state.second_account;
  byId("muted-count").textContent = state.muted.length;

  for (const element of all("[data-update-status]")) element.textContent = state.update_status;
  byId("update-action").textContent = state.update_action;
  document.querySelector("[data-action=remove-second]").disabled = !state.has_second_profile;
  byId("troubleshooting").hidden = !state.clear_main_cache && !state.clear_second_cache;
  document.querySelector('[data-action="clear-cache/main"]').hidden = !state.clear_main_cache;
  document.querySelector('[data-action="clear-cache/second"]').hidden = !state.clear_second_cache;

  renderPause();
  renderMutes(state.muted);
  renderDay();
}

// Keep the last reading on screen while ordinary Settings updates arrive.
function renderDetails(details, copied) {
  byId("details").replaceChildren(...details.map(([label, value]) => {
    const row = document.createElement("div");
    const term = document.createElement("dt");
    term.textContent = label;
    const description = document.createElement("dd");
    description.textContent = value;
    row.append(term, description);
    return row;
  }));

  if (copied) {
    copy.textContent = strings.about_copied;
    clearTimeout(resetCopyLabel);
    resetCopyLabel = setTimeout(() => { copy.textContent = strings.about_copy_details; }, 2500);
  }
}

for (const group of all("[data-pause]")) {
  const status = document.createElement("p");
  const button = document.createElement("button");
  button.type = "button";
  if (group.dataset.pause === "primary") button.className = "primary";
  button.addEventListener("click", () => send(state.paused_until ? "resume" : "pause-hour"));
  group.append(status, button);
}

function renderPause() {
  for (const group of all("[data-pause]")) {
    const [status, button] = group.children;
    status.hidden = !state.paused_until;
    status.textContent = state.paused_until ?? "";
    button.textContent = state.paused_until ? strings.resume_notifications : strings.pause_hour;
  }
}

const clock = (hour) => String(hour).padStart(2, "0") + ":00";

function renderDay() {
  const now = new Date();
  const time = now.getHours() + now.getMinutes() / 60;
  const percent = (hour) => (hour / 24) * 100 + "%";
  const [start, end] = state.quiet_range ?? [0, 0];
  const spans = start === end ? [] : start < end ? [[start, end]] : [[0, end], [start, 24]];
  const quiet = spans.some(([from, to]) => time >= from && time < to);

  byId("quiet-status").textContent = state.paused_until ?? (spans.length === 0 ? strings.quiet_off
    : quiet ? fill(strings.quiet_until, "time", clock(end))
    : fill(strings.quiet_from, "time", clock(start)));

  byId("day-track").replaceChildren(...spans.map(([from, to]) => {
    const span = document.createElement("i");
    span.style.left = percent(from);
    span.style.width = percent(to - from);
    return span;
  }));
  byId("day-now").style.left = percent(time);

  const track = byId("day-labels");
  const labels = [[time, strings.quiet_now]];
  // A label at midnight would hang over the end of the bar.
  for (const hour of spans.length === 0 ? [] : [start, end]) {
    if (hour > 0) labels.push([hour, clock(hour)]);
  }
  track.replaceChildren();
  const taken = [];
  for (const [hour, text] of labels) {
    const label = document.createElement("span");
    label.textContent = text;
    track.append(label);
    const half = label.offsetWidth / 2;
    const middle = Math.min(Math.max((hour / 24) * track.clientWidth, half), track.clientWidth - half);
    // Leave out an hour that would run into the current time.
    if (taken.some((other) => Math.abs(other.middle - middle) < other.half + half + 8)) {
      label.remove();
      continue;
    }
    taken.push({ middle, half });
    label.style.left = middle + "px";
  }
}
setInterval(renderDay, 30_000);
new ResizeObserver(renderDay).observe(document.querySelector(".day"));

function renderMutes(items) {
  for (const note of all("[data-muted-none]")) note.hidden = items.length > 0;
  document.querySelector("[data-action=unmute-all]").disabled = items.length === 0;
  for (const list of all("[data-mutes]")) {
    const limit = Number(list.dataset.limit ?? Infinity);
    if (list.dataset.limit) byId("show-all-mutes").hidden = items.length <= limit;
    const focused = list.contains(document.activeElement) ? document.activeElement.dataset.tag : null;
    list.replaceChildren();
    let nextFocus;
    for (const { tag, title, ends } of items.slice(0, limit)) {
      const item = document.createElement("li");
      const description = document.createElement("div");
      const sender = document.createElement("div");
      sender.textContent = title;
      const end = document.createElement("small");
      end.textContent = ends;
      description.append(sender, end);
      const unmute = document.createElement("button");
      unmute.type = "button";
      unmute.textContent = strings.unmute;
      unmute.dataset.tag = tag;
      unmute.setAttribute("aria-label", fill(strings.unmute_sender, "sender", title));
      unmute.addEventListener("click", () => send("unmute/" + tag));
      if (tag === focused) nextFocus = unmute;
      item.append(description, unmute);
      list.append(item);
    }
    if (focused) {
      const heading = list.closest("section").querySelector("h2[tabindex]");
      (nextFocus ?? list.querySelector("button") ?? heading).focus();
    }
  }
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
    send("set/" + key + "/" + value);
  });
}

for (const button of all("[data-action]")) {
  button.addEventListener("click", () => send(button.dataset.action));
}

const copy = document.querySelector("[data-action=copy-details]");
let resetCopyLabel;
copy.addEventListener("click", () => clearTimeout(refreshTimer));

Object.defineProperty(window, "textPierDetails", { value: renderDetails });
Object.defineProperty(window, "textPierSettingsRender", { value: render });
Object.defineProperty(window, "textPierSettingsOpen", { value: openPage });
openPage(initial.page);
render(initial.state);
if (initial.state?.details) renderDetails(initial.state.details);
