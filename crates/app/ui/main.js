/* LangowanServer dashboard v0 — vanilla JS, no build step, no framework.
 *
 * All visible strings come from the translation bundle resolved on the Rust
 * side (fluent, see locales/*.ftl and docs/adr/ADR-0004.md). The frontend
 * only renders keys; there are zero hardcoded UI strings here (enforced by
 * .github/scripts/check_i18n.sh in CI).
 *
 * When window.__TAURI__ is absent (opened in a plain browser, e.g. for UI
 * review or CI screenshots), the page runs in DEMO MODE: a mock backend and
 * the FTL files fetched relative to the repository root stand in for the
 * desktop commands. The demo banner states this clearly; nothing in demo
 * mode touches real services.
 */

"use strict";

const SUPPORTED_LOCALES = ["en", "id", "es", "fr", "de", "pt-BR", "zh-CN", "ru", "ja", "ko", "ar", "hi"];
// Right-to-left locales get dir="rtl" on <html> (M0: Arabic).
const RTL_LOCALES = ["ar"];
const REFRESH_INTERVAL_MS = 10000;

/* ------------------------------------------------------------------ */
/* Backend access: real Tauri commands, or the demo mock               */
/* ------------------------------------------------------------------ */

const tauri = window.__TAURI__;
const isDemo = !tauri || !tauri.core || !tauri.core.invoke;
const invoke = isDemo
  ? demoInvoke
  : tauri.core.invoke.bind(tauri.core);

/* ------------------------------------------------------------------ */
/* Demo backend (browser-only)                                         */
/* ------------------------------------------------------------------ */

let demoLocale = "en";
const demoServices = [
  { id: "demo-web", display_name: "Demo Web (nginx)", kind_key: "kind-web-server", state: "stopped", pid: null, enabled: true, can_control: true, ports: [{ port: 8080, proto_key: "proto-tcp", in_use: false }] },
  { id: "demo-db", display_name: "Demo DB (mysql)", kind_key: "kind-database", state: "stopped", pid: null, enabled: true, can_control: true, ports: [{ port: 3306, proto_key: "proto-tcp", in_use: false }] },
  { id: "demo-pg", display_name: "Demo DB (postgresql)", kind_key: "kind-database", state: "unknown", pid: null, enabled: true, can_control: false, deferred_runtime: "postgresql", ports: [] },
  { id: "demo-disabled", display_name: "Example disabled entry", kind_key: "kind-tool", state: "stopped", pid: null, enabled: false, can_control: false, ports: [] },
];

const demoEvents = [
  { time_label: "2026-11-29T09:00:00Z", backend: "plain", action: "start", service: "demo-web", outcome: "ok", detail: "Running" },
  { time_label: "2026-11-29T09:05:00Z", backend: "plain", action: "stop", service: "demo-web", outcome: "ok", detail: "Stopped" },
];

function demoFormat(template, vars) {
  return template.replace(/\{\$(\w+)\}/g, (_, name) => (vars && vars[name] !== undefined ? vars[name] : "?"));
}

async function demoFtl(locale) {
  const res = await fetch(`/locales/${locale}.ftl`);
  if (!res.ok) throw new Error(`fetch failed: ${res.status}`);
  const map = {};
  for (const line of (await res.text()).split("\n")) {
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("#")) continue;
    const eq = trimmed.indexOf(" = ");
    if (eq > 0) map[trimmed.slice(0, eq)] = trimmed.slice(eq + 3);
  }
  return map;
}

async function demoText(path) {
  const res = await fetch(path);
  if (!res.ok) throw new Error(`fetch failed: ${res.status}`);
  return res.text();
}

async function demoInvoke(cmd, args = {}) {
  switch (cmd) {
    case "get_locale":
      return demoLocale;
    case "get_translations":
      return await demoFtl(args.locale);
    case "set_locale":
      demoLocale = args.locale;
      return await demoFtl(args.locale);
    case "about_content":
      return {
        about: await demoText("/about/about.md"),
        license: await demoText("/about/license.md"),
        donate: await demoText("/about/donate.md"),
      };
    case "dashboard_state":
      return {
        locale: demoLocale,
        app_version: "0.1.0",
        version_label: demoFormat(strings["footer-version"], { version: "0.1.0" }),
        stack_label: demoFormat(strings["dash-stack-line"], { name: "demo" }),
        stack_path: "examples/dev-stack.toml (demo)",
        stack_error: null,
        services: demoServices.map((svc) => ({
          id: svc.id,
          display_name: svc.display_name,
          kind_label: strings[svc.kind_key] ?? svc.kind_key,
          state_label: svc.enabled ? (strings[`state-${svc.state}`] ?? svc.state) : (strings["state-disabled"] ?? "disabled"),
          state_raw: svc.enabled ? svc.state : "disabled",
          pid: svc.pid,
          enabled: svc.enabled,
          can_control: svc.can_control,
          control_hint: svc.deferred_runtime
            ? demoFormat(strings["card-deferred-hint"] ?? "deferred: {$runtime}", { runtime: svc.deferred_runtime })
            : (svc.can_control ? null : (strings["card-no-control-hint"] ?? null)),
          management_native: false,
          ports: svc.ports.map((p) => ({
            port: p.port,
            protocol_label: strings[p.proto_key] ?? "?",
            state_label: strings[p.in_use ? "port-in-use" : "port-free"] ?? "?",
            in_use: p.in_use,
          })),
        })),
      };
    case "service_events":
      return demoEvents;
    case "service_action": {
      const svc = demoServices.find((s) => s.id === args.id);
      if (!svc || !svc.can_control) throw new Error(strings["card-no-control-hint"] ?? "not controllable");
      if (args.action === "start") {
        if (svc.state === "running") throw new Error(demoFormat(strings["msg-already-running"], { id: svc.id }));
        svc.state = "running";
        svc.pid = 4242;
        svc.ports.forEach((p) => { p.in_use = true; });
        return demoFormat(strings["msg-started"], { id: svc.id, pid: svc.pid });
      }
      if (args.action === "stop") {
        if (svc.state !== "running") throw new Error(demoFormat(strings["msg-not-running"], { id: svc.id }));
        svc.state = "stopped";
        svc.pid = null;
        svc.ports.forEach((p) => { p.in_use = false; });
        return demoFormat(strings["msg-stopped"], { id: svc.id });
      }
      if (args.action === "restart") {
        if (svc.state !== "running") throw new Error(demoFormat(strings["msg-not-running"], { id: svc.id }));
        return demoFormat(strings["msg-restarted"], { id: svc.id });
      }
      throw new Error(demoFormat(strings["msg-unsupported-action"], { action: args.action }));
    }
    default:
      throw new Error(`unknown command: ${cmd}`);
  }
}

/* ------------------------------------------------------------------ */
/* i18n plumbing                                                       */
/* ------------------------------------------------------------------ */

let strings = {};
let currentLocale = "en";

function tr(key) {
  return strings[key] ?? key;
}

function applyStaticStrings() {
  document.querySelectorAll("[data-i18n]").forEach((node) => {
    node.textContent = tr(node.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-title]").forEach((node) => {
    node.title = tr(node.dataset.i18nTitle);
  });
  document.documentElement.lang = currentLocale;
  // Keys are lowercase dash ids, so "pt-BR" -> "locale-name-pt-br".
  document.documentElement.dir = RTL_LOCALES.includes(currentLocale) ? "rtl" : "ltr";
}

function renderLocaleOptions() {
  const select = document.getElementById("locale-select");
  select.textContent = "";
  for (const locale of SUPPORTED_LOCALES) {
    const option = document.createElement("option");
    option.value = locale;
    option.textContent = tr(`locale-name-${locale.toLowerCase()}`);
    select.appendChild(option);
  }
  select.value = currentLocale;
}

async function switchLocale(locale) {
  if (!SUPPORTED_LOCALES.includes(locale)) return;
  currentLocale = locale;
  strings = await invoke("get_translations", { locale });
  applyStaticStrings();
  renderLocaleOptions();
  await refresh();
}

/* ------------------------------------------------------------------ */
/* Dashboard rendering                                                 */
/* ------------------------------------------------------------------ */

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function metaRow(label, valueNode) {
  const row = el("div", "meta-row");
  row.appendChild(el("span", "meta-label", label));
  row.appendChild(valueNode);
  return row;
}

function actionButton(id, action, label, disabled, title) {
  const button = el("button", "", label);
  button.type = "button";
  button.dataset.action = action;
  button.dataset.id = id;
  button.disabled = disabled;
  if (title) button.title = title;
  return button;
}

function cardNode(svc) {
  const card = el("article", `card state-${svc.state_raw}`);

  const head = el("div", "card-head");
  head.appendChild(el("h3", "", svc.display_name));
  head.appendChild(el("span", "kind", svc.kind_label));
  card.appendChild(head);

  const meta = el("div", "card-meta");
  meta.appendChild(metaRow(tr("card-state-label"), el("span", `state ${svc.state_raw}`, svc.state_label)));
  if (svc.pid !== null && svc.pid !== undefined) {
    meta.appendChild(metaRow(tr("card-pid-label"), el("span", "", String(svc.pid))));
  }
  if (svc.ports.length > 0) {
    const portsText = svc.ports
      .map((p) => `${p.port}/${p.protocol_label} — ${p.state_label}`)
      .join(", ");
    const portsRow = el("div", "ports", "");
    portsRow.appendChild(el("span", "meta-label", tr("card-ports-label")));
    portsRow.appendChild(el("span", "", portsText));
    meta.appendChild(portsRow);
  }
  card.appendChild(meta);

  const actions = el("div", "card-actions");
  const noControl = !svc.can_control;
  const running = svc.state_raw === "running";
  const hint = noControl ? (svc.control_hint ?? tr("card-no-control-hint")) : "";
  actions.appendChild(actionButton(svc.id, "start", tr("btn-start"), noControl || running, hint));
  actions.appendChild(actionButton(svc.id, "stop", tr("btn-stop"), noControl || !running, hint));
  actions.appendChild(actionButton(svc.id, "restart", tr("btn-restart"), noControl || !running, hint));
  card.appendChild(actions);

  return card;
}

function renderEvents(events) {
  const list = document.getElementById("events-list");
  const empty = document.getElementById("events-empty");
  list.textContent = "";
  empty.hidden = events.length > 0;
  for (const ev of events) {
    const item = el("li", `event outcome-${ev.outcome}`);
    item.appendChild(el("span", "event-time", ev.time_label));
    item.appendChild(el("span", "event-backend", ev.backend));
    item.appendChild(el("span", "event-action", ev.action));
    item.appendChild(el("span", "event-service", ev.service));
    item.appendChild(el("span", "event-outcome", ev.outcome));
    if (ev.detail) item.appendChild(el("span", "event-detail", ev.detail));
    list.appendChild(item);
  }
}

function render(state) {
  document.getElementById("footer-version").textContent = state.version_label;

  const stackBar = document.getElementById("stack-bar");
  stackBar.hidden = state.stack_label === null || state.stack_label === undefined;
  if (state.stack_label) {
    document.getElementById("stack-label").textContent = state.stack_label;
    document.getElementById("stack-path").textContent = state.stack_path ?? "";
  }

  const stackError = document.getElementById("stack-error");
  stackError.hidden = !state.stack_error;
  if (state.stack_error) stackError.textContent = state.stack_error;

  const emptyState = document.getElementById("empty-state");
  emptyState.hidden = state.stack_label !== null && state.stack_label !== undefined;

  const cards = document.getElementById("cards");
  cards.textContent = "";
  for (const svc of state.services) cards.appendChild(cardNode(svc));
}

async function refresh() {
  const state = await invoke("dashboard_state");
  render(state);
  try {
    renderEvents(await invoke("service_events", { lines: 50 }));
  } catch (err) {
    // The activity panel is best-effort; the dashboard stays primary.
    // (No flash: an event-panel failure would otherwise spam every refresh.)
    console.warn("service_events failed:", err);
  }
}

let statusTimer = null;
function flash(message, isError) {
  const line = document.getElementById("status-line");
  line.textContent = message;
  line.classList.toggle("error", Boolean(isError));
  if (statusTimer) clearTimeout(statusTimer);
  statusTimer = setTimeout(() => {
    line.textContent = "";
    line.classList.remove("error");
  }, 6000);
}

/* ------------------------------------------------------------------ */
/* Panels (tabs)                                                       */
/* ------------------------------------------------------------------ */

function showPanel(name) {
  document.getElementById("panel-dashboard").hidden = name !== "dashboard";
  document.getElementById("panel-about").hidden = name !== "about";
  document.getElementById("tab-dashboard").classList.toggle("active", name === "dashboard");
  document.getElementById("tab-about").classList.toggle("active", name === "about");
}

async function loadAbout() {
  const content = await invoke("about_content");
  document.getElementById("about-about").textContent = content.about;
  document.getElementById("about-license").textContent = content.license;
  document.getElementById("about-donate").textContent = content.donate;
}

/* ------------------------------------------------------------------ */
/* Init                                                                */
/* ------------------------------------------------------------------ */

async function init() {
  document.getElementById("demo-banner").hidden = !isDemo;

  document.getElementById("locale-select").addEventListener("change", async (event) => {
    try {
      await switchLocale(event.target.value);
    } catch (err) {
      flash(String(err), true);
    }
  });

  document.getElementById("tab-dashboard").addEventListener("click", () => showPanel("dashboard"));
  document.getElementById("tab-about").addEventListener("click", async () => {
    showPanel("about");
    try {
      await loadAbout();
    } catch (err) {
      flash(String(err), true);
    }
  });
  document.getElementById("about-back").addEventListener("click", () => showPanel("dashboard"));

  document.getElementById("cards").addEventListener("click", async (event) => {
    const button = event.target.closest("button[data-action]");
    if (!button || button.disabled) return;
    try {
      const message = await invoke("service_action", { id: button.dataset.id, action: button.dataset.action });
      flash(message);
    } catch (err) {
      flash(String(err), true);
    }
    await refresh();
  });

  const locale = await invoke("get_locale").catch(() => "en");
  await switchLocale(locale);
  setInterval(() => { refresh().catch(() => {}); }, REFRESH_INTERVAL_MS);
}

init().catch((err) => {
  const line = document.getElementById("status-line");
  line.textContent = String(err);
  line.classList.add("error");
});
