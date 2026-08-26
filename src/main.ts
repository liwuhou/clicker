import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type TaskState = "idle" | "configured" | "starting" | "running" | "stopping" | "completed" | "stopped" | "error";
type Point = { x: number; y: number };
type TaskStatus = { state: TaskState; clickCount: number; message?: string | null };
type PermissionStatus =
  | { status: "granted" }
  | { status: "missing"; reason: string; settingsUrl?: string | null }
  | { status: "unsupported"; reason: string };

type ClickConfig = {
  target: { mode: "fixed"; point: Point } | { mode: "currentPointer" };
  button: "left" | "right";
  interval_ms: number;
  click_limit: number | null;
  max_duration_ms: number | null;
};

const app = document.querySelector<HTMLDivElement>("#app");
if (!app) throw new Error("Application root was not found");

let status: TaskStatus = { state: "idle", clickCount: 0, message: null };
let permission: PermissionStatus = { status: "unsupported", reason: "正在检查系统权限…" };
let hotkey = "CommandOrControl+Shift+C";
let registeredHotkey: string | null = null;
let hotkeyState = "未注册";
let hotkeyPressed = false;
let feedback = "";
let fixedPoint: Point = { x: 0, y: 0 };

app.innerHTML = `
  <section class="shell">
    <header class="hero">
      <div>
        <p class="eyebrow">DESKTOP AUTOMATION</p>
        <h1>Clicker</h1>
        <p class="subtitle">跨平台、可控、随时停止的连点器。</p>
      </div>
      <div class="platform-pill" id="permission-pill">检查权限</div>
    </header>

    <section class="status-card" id="status-card" data-state="idle">
      <div class="status-mark"><span class="state-dot"></span></div>
      <div class="status-copy">
        <span class="label">当前状态</span>
        <strong id="status-title">准备就绪</strong>
        <span id="status-message">完成配置后即可开始。</span>
      </div>
      <span class="click-count" id="click-count">0 次</span>
    </section>

    <form class="panel" id="config-form">
      <div class="panel-heading">
        <div><span class="section-kicker">01</span><h2>点击设置</h2></div>
        <span class="muted">第一版基础能力</span>
      </div>
      <div class="field-grid">
        <label class="field full">
          <span>点击目标</span>
          <select id="target-mode">
            <option value="currentPointer">开始时的当前鼠标位置</option>
            <option value="fixed">固定屏幕坐标</option>
          </select>
        </label>
        <div class="coordinate-row full" id="coordinate-row" hidden>
          <label class="field"><span>X 坐标</span><input id="point-x" type="number" step="1" value="0" /></label>
          <label class="field"><span>Y 坐标</span><input id="point-y" type="number" step="1" value="0" /></label>
          <button class="button secondary capture" type="button" id="capture-point">捕获当前位置</button>
        </div>
        <label class="field">
          <span>鼠标按键</span>
          <select id="mouse-button"><option value="left">左键</option><option value="right">右键</option></select>
        </label>
        <label class="field">
          <span>点击间隔 <small>毫秒</small></span>
          <input id="interval" type="number" min="1" step="1" value="100" required />
        </label>
        <label class="field">
          <span>点击次数 <small>0 = 持续</small></span>
          <input id="click-limit" type="number" min="0" step="1" value="10" required />
        </label>
        <label class="field">
          <span>最大时长 <small>分钟，可选</small></span>
          <input id="max-duration" type="number" min="0" step="1" value="30" />
        </label>
      </div>
      <div class="permission-box" id="permission-box"></div>
      <div class="actions">
        <button class="button primary" id="toggle-task" type="submit">开始点击</button>
        <button class="button danger" id="stop-task" type="button" disabled>停止</button>
      </div>
      <p class="feedback" id="feedback" role="status"></p>
    </form>

    <section class="panel hotkey-panel">
      <div class="panel-heading">
        <div><span class="section-kicker">02</span><h2>全局热键</h2></div>
        <span class="hotkey-state" id="hotkey-state">未注册</span>
      </div>
      <p class="panel-note">应用失去焦点后仍可用。按一次开始，再按一次停止。</p>
      <div class="hotkey-row">
        <input id="hotkey" value="CommandOrControl+Shift+C" aria-label="全局热键" />
        <button class="button secondary" id="register-hotkey" type="button">注册热键</button>
      </div>
      <p class="hint">格式示例：<code>CommandOrControl+Shift+C</code>。热键冲突时任务保持停止。</p>
    </section>

    <footer><span>停止按钮始终可用</span><span>•</span><span>系统权限由平台控制</span></footer>
  </section>
`;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const targetMode = $("target-mode") as HTMLSelectElement;
const coordinateRow = $("coordinate-row");
const permissionPill = $("permission-pill");
const permissionBox = $("permission-box");
const form = $("config-form") as HTMLFormElement;
const toggleButton = $("toggle-task") as HTMLButtonElement;
const stopButton = $("stop-task") as HTMLButtonElement;
const feedbackElement = $("feedback");

function setFeedback(message: string, error = false) {
  feedback = message;
  feedbackElement.textContent = message;
  feedbackElement.dataset.error = String(error);
}

function stateLabel(value: TaskState) {
  return { idle: "准备就绪", configured: "已配置", starting: "正在准备", running: "点击中", stopping: "正在停止", completed: "已完成", stopped: "已停止", error: "需要处理" }[value];
}

function renderStatus() {
  const card = $("status-card");
  card.dataset.state = status.state;
  $("status-title").textContent = stateLabel(status.state);
  $("status-message").textContent = status.message ?? (status.state === "running" ? "全局热键可停止任务。" : "完成配置后即可开始。");
  $("click-count").textContent = `${status.clickCount} 次`;
  const running = status.state === "starting" || status.state === "running" || status.state === "stopping";
  toggleButton.textContent = running ? "运行中" : "开始点击";
  toggleButton.disabled = running;
  stopButton.disabled = !running;
}

function renderPermission() {
  if (permission.status === "granted") {
    permissionPill.textContent = "权限已就绪";
    permissionPill.dataset.state = "good";
    permissionBox.innerHTML = `<strong>可以开始</strong><span>当前平台允许发送鼠标事件。</span>`;
    return;
  }
  permissionPill.textContent = permission.status === "missing" ? "需要权限" : "不受支持";
  permissionPill.dataset.state = "warning";
  permissionBox.innerHTML = `<strong>${permission.status === "missing" ? "需要系统权限" : "当前平台不受支持"}</strong><span>${permission.reason}</span>${permission.status === "missing" ? '<button class="text-button" id="open-settings" type="button">打开系统设置</button>' : ""}`;
  document.getElementById("open-settings")?.addEventListener("click", async () => {
    try { await invoke("open_permission_settings"); setFeedback("已打开系统设置，请授权后重新检查。", false); } catch (error) { setFeedback(String(error), true); }
  });
}

function buildConfig(): ClickConfig {
  const interval = Number(($("interval") as HTMLInputElement).value);
  const limit = Number(($("click-limit") as HTMLInputElement).value);
  const maxDuration = Number(($("max-duration") as HTMLInputElement).value);
  const target = targetMode.value === "fixed" ? { mode: "fixed" as const, point: fixedPoint } : { mode: "currentPointer" as const };
  return {
    target,
    button: ($("mouse-button") as HTMLSelectElement).value as "left" | "right",
    interval_ms: interval,
    click_limit: limit === 0 ? null : limit,
    max_duration_ms: maxDuration === 0 ? null : maxDuration * 60_000,
  };
}

async function configureTask() {
  try {
    await invoke<TaskStatus>("configure", { config: buildConfig() });
    setFeedback("配置已更新。", false);
    renderStatus();
  } catch (error) {
    setFeedback(String(error), true);
    throw error;
  }
}

async function toggleTask() {
  if (status.state === "running" || status.state === "stopping") {
    await invoke("stop");
    return;
  }
  await configureTask();
  await invoke("start");
}

async function handleHotkey() {
  if (hotkeyPressed) return;
  hotkeyPressed = true;
  try {
    const current = await invoke<TaskStatus>("snapshot");
    if (current.state === "running" || current.state === "stopping") await invoke("stop");
    else await toggleTask();
  } catch (error) {
    setFeedback(String(error), true);
  } finally {
    window.setTimeout(() => { hotkeyPressed = false; }, 120);
  }
}

async function registerHotkey() {
  const input = $("hotkey") as HTMLInputElement;
  const next = input.value.trim();
  if (!next) { setFeedback("请输入全局热键。", true); return; }
  try {
    await invoke("register_hotkey", { binding: next });
    registeredHotkey = next;
    hotkey = next;
    hotkeyState = `已注册 · ${next}`;
    $("hotkey-state").textContent = hotkeyState;
    $("hotkey-state").dataset.state = "good";
    setFeedback("全局热键已注册。", false);
  } catch (error) {
    registeredHotkey = null;
    hotkeyState = "注册失败";
    $("hotkey-state").textContent = hotkeyState;
    $("hotkey-state").dataset.state = "error";
    setFeedback(`热键注册失败：${String(error)}`, true);
  }
}

targetMode.addEventListener("change", () => {
  coordinateRow.hidden = targetMode.value !== "fixed";
});
$("point-x").addEventListener("input", (event) => { fixedPoint.x = Number((event.target as HTMLInputElement).value); });
$("point-y").addEventListener("input", (event) => { fixedPoint.y = Number((event.target as HTMLInputElement).value); });
$("capture-point").addEventListener("click", async () => {
  try {
    fixedPoint = await invoke<Point>("capture_pointer");
    ($("point-x") as HTMLInputElement).value = String(fixedPoint.x);
    ($("point-y") as HTMLInputElement).value = String(fixedPoint.y);
    setFeedback(`已捕获坐标 (${fixedPoint.x}, ${fixedPoint.y})。`, false);
  } catch (error) { setFeedback(String(error), true); }
});
form.addEventListener("submit", async (event) => {
  event.preventDefault();
  try { await toggleTask(); } catch (error) { setFeedback(String(error), true); }
});
stopButton.addEventListener("click", () => { void invoke("stop"); });
$("register-hotkey").addEventListener("click", () => { void registerHotkey(); });

void listen<TaskStatus>("task-status", (event) => { status = event.payload; renderStatus(); });
void listen("global-hotkey-pressed", () => { void handleHotkey(); });
void (async () => {
  try {
    permission = await invoke<PermissionStatus>("permission_status");
    renderPermission();
    status = await invoke<TaskStatus>("snapshot");
    renderStatus();
    await registerHotkey();
  } catch (error) {
    renderPermission();
    setFeedback(`应用初始化失败：${String(error)}`, true);
  }
})();

renderPermission();
renderStatus();
