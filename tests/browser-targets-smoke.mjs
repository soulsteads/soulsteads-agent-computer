// Run against disposable, network-disabled Podman Chromium and local Vela.
import assert from "node:assert/strict";
import { execFile, spawn, spawnSync } from "node:child_process";
import { mkdtemp, readFile, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { promisify } from "node:util";
import { createServer } from "node:net";

const exec = promisify(execFile);
const { chromium } = await import(process.env.PLAYWRIGHT_MODULE || "playwright");
const [binary, workspace] = process.argv.slice(2);
assert(binary && workspace, "pass the Agent Computer binary and disposable workspace");
const mobile = process.env.SMOKE_MOBILE === "1";
const offline = process.env.SMOKE_VELA_UNAVAILABLE === "1";
const folder = await mkdtemp(join(tmpdir(), "ac-reviewed-browser-"));
const sample = join(folder, "sample");
const key = join(folder, "viewer.key");
let child, browser, offlinePort;
async function installFixture(file) {
  try {
    await exec("/bin/sh", [
      "-c", 'exec "$1" artifact import "$2" "$3" < "$4"',
      "browser-targets-smoke", resolve(binary), workspace, file, join(sample, file),
    ]);
  } catch (error) {
    if (!error.stderr?.includes("artifact already exists")) throw error;
    const existing = await exec(resolve(binary), ["artifact", "read", workspace, file]);
    assert.equal(existing.stdout, await readFile(join(sample, file), "utf8"));
  }
}
try {
  await exec(resolve(binary), ["browser", "target-demo", sample]);
  const negativeFile = "reviewed-button-refusals.html";
  const negative = `<!doctype html><meta charset="utf-8"><title>Refusal checks</title>
<p id="status">No activation</p>
<button type="button" id="summary" onclick="document.getElementById('status').textContent='Clicked'">Show summary</button>
<button type="button" id="duplicate" onclick="document.getElementById('status').textContent='Clicked'">Show summary</button>
<button type="button" id="details" disabled onclick="document.getElementById('status').textContent='Clicked'">Show details</button>`;
  await writeFile(join(sample, negativeFile), negative);
  await installFixture("report.html");
  await installFixture(negativeFile);
  const workflow = "reviewed-workflow.html";
  await writeFile(join(sample, workflow), await readFile(new URL(`fixtures/${workflow}`, import.meta.url)));
  await installFixture(workflow);
  const picked = join(folder, "picked.json");
  const setup = spawnSync(resolve(binary), [
    "browser", "target-setup", workspace, "reviewed-setup", "report.html", picked,
  ], {
    encoding: "utf8",
    input: [
      "1 2", "picked_report", "Open the short overview.", "Show the overview totals.", "yes",
      "Show the detailed groups.", "", "",
    ].join("\n"),
  });
  assert.equal(setup.status, 0, setup.stderr);
  const [pickedTask] = JSON.parse(await readFile(picked, "utf8")).tasks;
  assert.deepEqual(pickedTask.targets.map(target => target.name), ["Show summary", "Show details"]);
  assert.equal(pickedTask.targets[0].button_id, "summary");
  assert.equal(pickedTask.targets[1].button_id, undefined);
  assert.equal((await stat(picked)).mode & 0o777, 0o600);
  const preferences = join(folder, "preferences.json");
  await exec(resolve(binary), ["settings", "init", preferences]);
  assert.equal((await stat(preferences)).mode & 0o777, 0o600);
  const configPath = join(sample, "targets.json");
  const config = JSON.parse(await readFile(configPath, "utf8"));
  if (offline) {
    // Hold a local endpoint that fails immediately, while the real browser
    // remains connected. Do not reconfigure or stop an installed Vela.
    offlinePort = createServer((socket) => socket.destroy());
    await new Promise((resolve) => offlinePort.listen(0, "127.0.0.1", resolve));
    config.port = offlinePort.address().port;
  }
  config.tasks.push({...config.tasks[0], id: "refusal_probe", page: negativeFile});
  const target = (id, name, description) => ({id, name, description, role: "button", button_id: id});
  config.tasks.push({
    id: "review_queue",
    page: workflow,
    intent: "Open the pending queue of releases waiting for review.",
    targets: [target("pending", "Open pending queue", "Open the queue of new releases still waiting for review."),
      target("archive", "Open release archive", "Open releases from previous completed reviews.")],
  }, {
    id: "review_warnings",
    page: workflow,
    intent: "Filter the current release queue to warnings only.",
    targets: [target("warnings", "Show warnings", "Filter records to show only warnings."),
      target("all", "Show all records", "Show every pending record, including non-warnings.")],
  });
  await writeFile(configPath, JSON.stringify(config));
  child = spawn(resolve(binary), [
    "mcp", workspace, "--allow-browser", "--vela-browser-targets", join(sample, "targets.json"),
    "--browser-web", key, "--allow-reviewed-browser-activation", "--settings", preferences,
  ]);
  const stderr = createInterface({ input: child.stderr });
  const output = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
  const viewer = await new Promise((resolve, reject) => {
    const timeout = setTimeout(() => reject(new Error("viewer did not start")), 12000);
    stderr.on("line", (line) => {
      const match = line.match(/^Agent Computer Browser: (http:\/\/127\.0\.0\.1:\d+\/)/);
      if (match) { clearTimeout(timeout); resolve(match[1]); }
      else process.stderr.write(line + "\n");
    });
    child.once("exit", (code) => { clearTimeout(timeout); reject(new Error(`MCP exited ${code}`)); });
  });
  let sequence = 0;
  async function rpc(method, params, notify = false) {
    const id = ++sequence;
    child.stdin.write(JSON.stringify({ jsonrpc: "2.0", method, params, ...(notify ? {} : { id }) }) + "\n");
    if (notify) return;
    const { value } = await output.next();
    assert(value, `MCP exited during ${method}`);
    const reply = JSON.parse(value);
    assert.equal(reply.id, id);
    assert.equal(reply.error, undefined, JSON.stringify(reply));
    return reply.result;
  }
  async function tool(name, args = {}, error = false) {
    const result = await rpc("tools/call", { name, arguments: args });
    const text = result.content[0].text;
    assert.equal(Boolean(result.isError), error, text);
    return error ? text : JSON.parse(text);
  }
  await rpc("initialize", {
    protocolVersion: "2025-11-25", capabilities: {},
    clientInfo: { name: "reviewed-target-smoke", version: "1" },
  });
  await rpc("notifications/initialized", {}, true);
  const listings = await rpc("tools/list", {});
  const recommend = listings.tools.find((tool) => tool.name === "browser_recommend_target");
  assert.deepEqual(recommend.inputSchema.properties.task.enum, ["refusal_probe", "report_summary", "review_queue", "review_warnings"]);
  assert.equal(recommend.annotations.readOnlyHint, true);
  assert(!listings.tools.some((tool) => tool.name.includes("activate")));
  await tool("browser_open", { profile: "reviewed-smoke", file: "report.html" });
  const before = await tool("browser_inspect");
  assert(before.nodes.every((node) => !node.name.includes("Summary view")));

  browser = await chromium.launch({
    ...(process.env.CHROMIUM_BINARY ? { executablePath: process.env.CHROMIUM_BINARY } : {}),
    args: ["--disable-background-networking"],
  });
  const page = await browser.newPage(mobile ? {
    viewport: {width: 375, height: 812}, isMobile: true, hasTouch: true,
  } : {viewport: {width: 1280, height: 900}});
  const press = async (name) => {
    const button = page.getByRole("button", {name, exact: true});
    await button.waitFor({state: "visible"});
    if (mobile) {
      const box = await button.boundingBox();
      assert(box && box.height >= 44, `touch target too short: ${name}`);
      await button.tap();
    } else {
      await button.focus();
      await page.keyboard.press("Enter");
    }
  };
  let requestsForVela = 0;
  page.on("request", (request) => {
    if (request.method() === "POST" && request.postDataJSON()?.op === "recommend_reviewed") requestsForVela++;
  });
  await page.goto(viewer);
  const viewerKey = (await readFile(key, "utf8")).trim();
  await page.getByLabel("Viewer access key").fill(viewerKey);
  await press("Connect");
  await press("Take control");
  await page.getByText("You’re in control").waitFor();
  await tool("browser_recommend_target", { task: "report_summary" }, true);

  const screen = page.locator("#screen");
  const initial = await screen.getAttribute("src");
  const sameFrame = await page.waitForResponse(async (response) => {
    if (!response.url().endsWith("/api") || !response.ok()
        || response.request().postDataJSON()?.op !== "frame") return false;
    const cached = await response.json();
    return cached.same_frame === true && !("png" in cached);
  });
  assert(sameFrame.ok());
  assert.equal(requestsForVela, 0);
  await page.getByLabel("Reviewed task").selectOption("report_summary");
  if (mobile) assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  const started = performance.now();
  await press("Ask Vela");
  if (offline) {
    await page.getByText("Vela is unavailable. You can select a reviewed button manually.").waitFor({timeout: 6000});
    assert.equal(await page.getByLabel("Reviewed button").inputValue(), "");
    assert(await page.getByRole("button", {name: "Activate button"}).isDisabled());
    await page.getByLabel("Reviewed button").selectOption("report_summary/summary");
  } else {
    await page.getByText("Vela recommends Show summary.").waitFor({timeout: 6000});
  }
  const recommendationMs = performance.now() - started;
  assert.equal(await page.getByLabel("Reviewed button").inputValue(), "report_summary/summary");
  assert.equal(await screen.getAttribute("src"), initial, "recommendation alone changed the page");
  const activationStarted = performance.now();
  if (mobile || offline) await press("Activate button");
  else {
    assert.equal(await page.evaluate(() => document.activeElement.id), "activate-reviewed");
    await page.keyboard.press("Enter");
  }
  await page.getByText("Reviewed button activated.").waitFor();
  await page.waitForFunction((before) => {
    const image = document.querySelector("#screen");
    return image.getAttribute("src") !== before && image.complete && image.naturalWidth > 0;
  }, initial);
  const activationMs = performance.now() - activationStarted;
  await press("Return to agent");
  await page.getByText("Watching", { exact: true }).waitFor();
  const after = await tool("browser_inspect");
  assert(after.nodes.some((node) => node.name === "Summary view · 12 records checked"));
  const decision = await tool("browser_recommend_target", { task: "report_summary" });
  if (offline) {
    assert.equal(decision.reason, "vela_unavailable");
    assert.equal(decision.target, null);
  } else {
    assert.equal(decision.target, "summary");
  }
  await tool("browser_navigate", { file: negativeFile });
  assert.match(await tool("browser_recommend_target", { task: "report_summary" }, true), /is not the task's reviewed workspace file/);
  const refusal = await tool("browser_recommend_target", { task: "refusal_probe" });
  assert.equal(refusal.reason, "insufficient_reviewed_targets");
  await press("Take control");
  await page.getByText("You’re in control").waitFor();
  assert.deepEqual(await page.getByLabel("Reviewed task").locator("option").evaluateAll(
    (entries) => entries.map((entry) => entry.value)), ["", "refusal_probe"]);
  for (const [target, rejected] of [
    ["refusal_probe/summary", "unavailable or ambiguous"],
    ["refusal_probe/details", "unavailable or ambiguous"],
  ]) {
    await page.getByLabel("Reviewed button").selectOption(target);
    await press("Activate button");
    await page.getByText(rejected, { exact: false }).waitFor();
  }
  await press("Return to agent");
  await page.getByText("Watching", { exact: true }).waitFor();
  assert((await tool("browser_inspect")).nodes.some((node) => node.name === "No activation"));
  if (!offline) {
    await tool("browser_navigate", { file: workflow });
    await press("Take control");
    await page.getByText("You’re in control").waitFor();
    assert.deepEqual(await page.getByLabel("Reviewed task").locator("option").evaluateAll(
      (entries) => entries.map((entry) => entry.value)), ["", "review_queue", "review_warnings"]);
    const selectTask = (task) => page.getByLabel("Reviewed task").selectOption(task);
    const frameChanged = (previous) => page.waitForFunction((before) => {
      const image = document.querySelector("#screen");
      return image.getAttribute("src") !== before && image.complete && image.naturalWidth > 0;
    }, previous);
    const ask = async (name) => {
      const at = performance.now();
      await press("Ask Vela");
      await page.getByText(`Vela recommends ${name}.`).waitFor({timeout: 6000});
      return performance.now() - at;
    };
    const activate = async () => {
      const before = await screen.getAttribute("src");
      const at = performance.now();
      await press("Activate button");
      await page.getByText("Reviewed button activated.").waitFor();
      await frameChanged(before);
      return performance.now() - at;
    };
    await selectTask("review_queue");
    const openQueueMs = await ask("Open pending queue");
    const queueImageMs = await activate();
    await selectTask("review_warnings");
    await ask("Show warnings");
    const exactOwnerRequest = page.waitForRequest((request) =>
      request.postDataJSON()?.op === "activate_reviewed");
    const beforeRefresh = await screen.getAttribute("src");
    const box = await screen.boundingBox();
    assert(box?.width);
    await screen.click({position: {x: box.width * 0.9, y: box.height * 0.056}});
    await frameChanged(beforeRefresh);
    const staleReply = page.waitForResponse((response) =>
      response.request().postDataJSON()?.op === "activate_reviewed");
    await press("Activate button");
    const stale = await staleReply;
    assert.equal(stale.status(), 409, "the replaced pending-list control was activated from the old recommendation");
    await page.getByText(/recommended button changed/).waitFor();
    const replay = (await exactOwnerRequest).postDataJSON();
    assert(replay.recommendation);
    const replayStatus = await page.evaluate(async ({replay, viewerKey}) => {
      const response = await fetch("/api", {method: "POST",
        headers: {"Authorization": "Bearer " + viewerKey, "Content-Type": "application/json"},
        body: JSON.stringify(replay)});
      return response.status;
    }, {replay, viewerKey});
    assert.equal(replayStatus, 409, "a stale recommendation request could be replayed");
    const filterMs = await ask("Show warnings");
    const filterImageMs = await activate();
    await press("Return to agent");
    await page.getByText("Watching", {exact: true}).waitFor();
    assert((await tool("browser_inspect")).nodes.some((node) => node.name === "Warnings filtered · revision 2"));
    assert.equal(requestsForVela, 4);
    console.log(`Dynamic queue: open ${Math.round(openQueueMs)} ms / ${Math.round(queueImageMs)} ms; filter ${Math.round(filterMs)} ms / ${Math.round(filterImageMs)} ms (recommendation / updated image)`);
  }
  await tool("browser_close");
  if (offline) {
    assert.equal(requestsForVela, 1);
    console.log("Unavailable Vela left the page unchanged, and the owner's reviewed manual choice worked after an explicit click.");
  } else {
    console.log(`${mobile ? "Mobile touch" : "Desktop keyboard"}: recommendation visible in ${Math.round(recommendationMs)} ms; activation to updated image in ${Math.round(activationMs)} ms`);
  }
} finally {
  await browser?.close();
  offlinePort?.close();
  if (child && child.exitCode === null) {
    child.stdin.end();
    await new Promise((resolve) => {
      const timer = setTimeout(() => { child.kill(); resolve(); }, 12000);
      child.once("exit", () => { clearTimeout(timer); resolve(); });
    });
  }
  await rm(folder, { force: true, recursive: true });
}
