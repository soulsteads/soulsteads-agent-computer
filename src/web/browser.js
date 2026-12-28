"use strict";

const $ = (id) => document.getElementById(id);
let key = "", control = null, tab = null, active = false, busy = false, connected = false;
let polling = null;
let draftVersion = 0;
let refreshMs = 850;
let frameId = null, stableFrames = 0;
let taskCatalog = "", targetCatalog = "";
let pendingRecommendation = null;
let storagePanel = null;
class InputRefused extends Error {}
class RequestFailed extends Error {}
const png = /^iVBORw0KGgo[A-Za-z0-9+/=]+$/;
const supported = new Set(["Tab", "Shift+Tab", "Enter", "Escape", "ArrowLeft", "ArrowRight",
  "ArrowUp", "ArrowDown", "Home", "End", "Backspace", "Delete"]);
const setStatus = (message = "") => { $("status").textContent = message; };
const focusTakeOrViewer = () => ($("take").disabled ? $("viewer") : $("take")).focus();

async function request(op, args = {}, endpoint = "/api") {
  const result = await fetch(endpoint, {
    method: "POST", cache: "no-store", credentials: "omit",
    headers: { Authorization: "Bearer " + key, "Content-Type": "application/json" },
    body: JSON.stringify({ op, ...args })
  });
  if (result.status === 403) throw new InputRefused("Viewer access denied. Check the key and reconnect.");
  if (!result.ok) {
    let message = "The browser viewer is unavailable.";
    const failure = await result.json().catch(() => null);
    message = failure?.error || message;
    if (result.status === 409 && message === "Browser busy") throw new InputRefused(message);
    if (failure?.error) throw new RequestFailed(message);
    throw new Error(message);
  }
  return result.json();
}

function draw(frame) {
  const focused = document.activeElement;
  if (Number.isInteger(frame.refresh_ms)) refreshMs = frame.refresh_ms;
  if (!frame.manual || frame.epoch !== control) control = null;
  const mine = control !== null;
  const received = typeof frame.png === "string" && png.test(frame.png);
  const unchanged = frame.same_frame === true && frameId !== null && frame.frame_id === frameId;
  active = received || unchanged;
  frameId = active && Number.isSafeInteger(frame.frame_id) ? frame.frame_id : null;
  stableFrames = unchanged ? stableFrames + 1 : 0;
  tab = active ? frame.tab : null;
  $("mode").textContent = mine ? "You’re in control" : frame.manual ? "Agent paused" : active ? "Watching" : "Waiting";
  $("screen").hidden = !active;
  if (received) $("screen").src = "data:image/png;base64," + frame.png;
  else if (!active) $("screen").removeAttribute("src");
  $("empty").hidden = active;
  $("take").disabled = !active || mine;
  $("return").disabled = !mine;
  $("input").hidden = !mine || !active;
  $("settings-storage").hidden = frame.settings_storage !== true;
  const tasks = mine && active ? frame.reviewed_tasks : null;
  const nextTaskCatalog = tasks?.length ? JSON.stringify(tasks) : "";
  $("recommend").hidden = !tasks?.length;
  if (nextTaskCatalog !== taskCatalog) {
    taskCatalog = nextTaskCatalog;
    const select = $("reviewed-task");
    select.replaceChildren(new Option("Choose a task", ""));
    for (const task of tasks || []) select.add(new Option(task.replaceAll("_", " "), task));
    select.value = tasks?.length === 1 ? tasks[0] : "";
    $("recommend-reviewed").disabled = !select.value;
    clearReviewedSelection();
  }
  const reviewed = mine && active ? frame.reviewed_targets : null;
  const nextTargetCatalog = reviewed?.length ? JSON.stringify(reviewed) : "";
  $("reviewed").hidden = !reviewed?.length;
  if (nextTargetCatalog !== targetCatalog) {
    targetCatalog = nextTargetCatalog;
    const select = $("reviewed-target");
    select.replaceChildren(new Option("Choose a button", ""));
    for (const {task, target, name} of reviewed || []) {
      select.add(new Option(name, `${task}/${target}`));
    }
    clearReviewedSelection();
  }
  document.body.dataset.manual = String(mine);
  // A control change disables the button the operator just activated.
  if (focused === $("take") && $("take").disabled) {
    (mine && active ? $("screen") : $("viewer")).focus();
  } else if (focused === $("return") && $("return").disabled) {
    focusTakeOrViewer();
  }
}

async function refresh() {
  draw(await request("frame", frameId === null ? {} : {known_frame: frameId}));
}
async function loop() {
  if (!connected) return;
  if (!busy && !document.hidden) {
    polling = refresh();
    try { await polling; }
    catch (error) { if (!busy && error.message !== "Browser busy") setStatus(error.message); }
    finally { polling = null; }
  }
  const delay = control === null && stableFrames >= 3 ? Math.min(refreshMs * 2, 5000) : refreshMs;
  setTimeout(loop, delay);
}
$("connect").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (busy) return;
  busy = true;
  key = $("secret").value.trim();
  $("secret").value = "";
  try {
    await refresh();
    const focusedConnect = $("connect").contains(document.activeElement);
    $("connect").hidden = true;
    $("viewer").hidden = false;
    if (focusedConnect) focusTakeOrViewer();
    setStatus();
    connected = true;
    setTimeout(loop, refreshMs);
  } catch (error) { key = ""; setStatus(error.message); }
  finally { busy = false; }
});

async function act(op, args = {}, onAcknowledged = null) {
  if (!connected || (op !== "take" && control === null)) return;
  if (busy) { setStatus("An input is in progress. Try again in a moment."); return; }
  // Bind the event to what the user saw, even if a frame is in flight.
  const target = { ...args, epoch: control, tab };
  busy = true;
  $("viewer").setAttribute("aria-busy", "true");
  let acknowledged = false;
  try {
    if (op === "recommend_reviewed") {
      clearReviewedSelection();
      setStatus("Asking Vela…");
    }
    if (polling) await polling.catch(() => {});
    const result = await request(op, target);
    acknowledged = true;
    if (onAcknowledged) onAcknowledged();
    if (op === "take") control = result.epoch;
    if (op === "return") { control = null; $("typed").value = ""; }
    if (op === "recommend_reviewed") {
      if ($("reviewed-task").value !== result.task) return;
      const selection = $("reviewed-target");
      selection.value = result.target ? `${result.task}/${result.target}` : "";
      pendingRecommendation = selection.value && result.recommendation ? result.recommendation : null;
      $("activate-reviewed").disabled = !selection.value;
      const messages = {
        insufficient_reviewed_targets: "Fewer than two reviewed targets are available.",
        target_changed: "The recommended target changed. Inspect the page before trying again.",
        uncertain: "Vela could not choose a target.",
        vela_unavailable: "Vela is unavailable. You can select a reviewed button manually.",
        vela_timeout: "Vela took too long. You can select a reviewed button manually.",
      };
      setStatus(result.target ? `Vela recommends ${result.target_name || result.target}.` : messages[result.reason] || "No recommendation.");
      if (selection.value && document.activeElement === $("recommend-reviewed")) {
        $("activate-reviewed").focus();
      }
    } else {
      if (op === "activate_reviewed") clearReviewedSelection();
      await refresh();
      setStatus(op === "activate_reviewed" ? "Reviewed button activated." : "");
    }
  } catch (error) {
    if (op === "activate_reviewed" && args.recommendation && !(error instanceof InputRefused)) {
      clearReviewedSelection();
    }
    if (op === "activate_reviewed" && acknowledged) setStatus("Reviewed button activated. The view could not refresh.");
    else if (op === "activate_reviewed" && !(error instanceof RequestFailed || error instanceof InputRefused)) {
      setStatus("Could not confirm activation. Check the page before trying again.");
    }
    else if (!onAcknowledged) setStatus(error.message);
    else if (acknowledged) setStatus("Text was sent, but the view could not refresh.");
    else if (error instanceof InputRefused) setStatus(`${error.message} Text was not sent; your draft is still here.`);
    else setStatus("Could not confirm delivery. Check the page before sending again.");
  }
  finally { busy = false; $("viewer").setAttribute("aria-busy", "false"); }
}
$("take").onclick = () => act("take");
$("return").onclick = () => act("return");
$("settings-storage").addEventListener("toggle", () => {
  if (!$("settings-storage").open) {
    storagePanel?.destroy();
    storagePanel = null;
    return;
  }
  if (!$("settings-storage").hidden && !storagePanel) {
    const storage = async (operation, payload) => {
      try {
        return await request(operation, payload, "/settings");
      } catch (error) {
        if (error instanceof InputRefused || error instanceof RequestFailed) {
          error.publicMessage = error.message;
        }
        throw error;
      }
    };
    storagePanel = window.SoulsteadsConfigStorage.mount($("settings-storage-controls"), {
      product: "computer",
      labels: {viewer_refresh_ms: "Viewer refresh interval (ms)", decision_timeout_ms: "Vela decision timeout (ms)"},
      status: () => storage("status"),
      preview: (intent) => storage("preview", {intent}),
      apply: (ticket) => storage("apply", {ticket}),
      cancel: (ticket) => storage("cancel", {ticket}),
    });
  }
});
function clearReviewedSelection() {
  pendingRecommendation = null;
  $("reviewed-target").value = "";
  $("activate-reviewed").disabled = true;
}
$("reviewed-task").addEventListener("change", (event) => {
  $("recommend-reviewed").disabled = !event.currentTarget.value;
  clearReviewedSelection();
  setStatus();
});
$("recommend-reviewed").onclick = () => {
  const task = $("reviewed-task").value;
  if (task) return act("recommend_reviewed", {task});
};
$("reviewed-target").addEventListener("change", (event) => {
  pendingRecommendation = null;
  $("activate-reviewed").disabled = !event.currentTarget.value;
  setStatus();
});
$("activate-reviewed").onclick = () => {
  const [task, target] = $("reviewed-target").value.split("/");
  if (task && target) {
    const recommendation = pendingRecommendation;
    return act("activate_reviewed", {task, target, ...(recommendation ? {recommendation} : {})});
  }
};
$("activate-reviewed").addEventListener("keydown", (event) => {
  if (event.repeat && event.key === "Enter") event.preventDefault();
});
$("screen").onclick = (event) => {
  if (!active || control === null) return;
  const rect = event.currentTarget.getBoundingClientRect();
  const x = Math.floor((event.clientX - rect.x) * 1024 / rect.width);
  const y = Math.floor((event.clientY - rect.y) * 768 / rect.height);
  act("click", { x, y });
};
$("screen").addEventListener("keydown", (event) => {
  if (control === null || event.ctrlKey || event.metaKey || event.altKey) return;
  const key = event.shiftKey && event.key === "Tab" ? "Shift+Tab" : event.key;
  // Keep Tab available to leave the remote view with a keyboard.
  if (key === "Tab" || key === "Shift+Tab") return;
  if (supported.has(key)) { event.preventDefault(); act("key", { key }); }
  else if ([...key].length === 1) { event.preventDefault(); act("type", {text: key}); }
});
$("typed").addEventListener("input", () => { draftVersion += 1; });
$("input").addEventListener("submit", (event) => {
  event.preventDefault();
  const draft = $("typed");
  const text = draft.value;
  const version = draftVersion;
  if (text) return act("type", { text }, () => {
    if (draftVersion === version && draft.value === text) draft.value = "";
  });
});
for (const button of document.querySelectorAll("[data-key]")) {
  button.onclick = () => act("key", {key: button.dataset.key});
}
for (const button of document.querySelectorAll("[data-scroll]")) {
  button.onclick = () => act("scroll", {delta_y: Number(button.dataset.scroll)});
}
