import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

type TaskState = "idle" | "configured" | "starting" | "running" | "stopping" | "completed" | "stopped" | "error";
type TaskStatus = { state: TaskState; clickCount: number; message?: string | null };
type PermissionStatus =
  | { status: "granted" }
  | { status: "missing"; reason: string; settingsUrl?: string | null }
  | { status: "unsupported"; reason: string };

type ClickConfig = {
  action:
    | { mode: "mouse"; button: "left" | "right" }
    | { mode: "keyboard"; key: string };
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
let hotkeyCaptureActive = false;
let hotkeyCaptureGuardUntil = 0;
let hotkeyBeforeCapture = hotkey;
let feedback = "";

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
        <div><span class="section-kicker">01</span><h2>重复设置</h2></div>
        <span class="muted">鼠标或键盘二选一</span>
      </div>
      <p class="live-pointer-note" id="action-note">鼠标模式开启后，每次点击都会读取当前鼠标位置，移动鼠标即可改变点击位置。</p>
      <div class="field-grid">
        <label class="field full">
          <span>重复类型</span>
          <select id="action-mode">
            <option value="mouse">鼠标连点</option>
            <option value="keyboard">键盘连键</option>
          </select>
        </label>
        <label class="field full" id="mouse-options">
          <span>鼠标按键</span>
          <select id="mouse-button"><option value="left">左键</option><option value="right">右键</option></select>
        </label>
        <label class="field full" id="keyboard-options" hidden>
          <span>键盘键位</span>
          <select id="keyboard-key">
            <option value="SPACE">空格</option>
            <option value="ENTER">Enter</option>
            <option value="TAB">Tab</option>
            <option value="BACKSPACE">Backspace</option>
            <option value="ESCAPE">Esc</option>
            <option value="A">A</option>
            <option value="B">B</option>
            <option value="C">C</option>
            <option value="D">D</option>
            <option value="E">E</option>
            <option value="F">F</option>
            <option value="G">G</option>
            <option value="H">H</option>
            <option value="J">J</option>
            <option value="K">K</option>
            <option value="L">L</option>
            <option value="M">M</option>
            <option value="N">N</option>
            <option value="O">O</option>
            <option value="P">P</option>
            <option value="Q">Q</option>
            <option value="R">R</option>
            <option value="S">S</option>
            <option value="T">T</option>
            <option value="U">U</option>
            <option value="V">V</option>
            <option value="W">W</option>
            <option value="X">X</option>
            <option value="Y">Y</option>
            <option value="Z">Z</option>
            <option value="LEFT">←</option>
            <option value="RIGHT">→</option>
            <option value="UP">↑</option>
            <option value="DOWN">↓</option>
          </select>
        </label>
        <label class="field">
          <span>重复间隔 <small>毫秒</small></span>
          <input id="interval" type="number" min="1" step="1" value="100" required />
        </label>
        <label class="field">
          <span>重复次数 <small>0 = 持续</small></span>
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
        <input id="hotkey" value="CommandOrControl+Shift+C" aria-describedby="hotkey-help" aria-label="全局热键，点击后按下组合键录制" autocomplete="off" readonly spellcheck="false" />
        <button class="button secondary" id="register-hotkey" type="button">注册热键</button>
      </div>
      <p class="hint" id="hotkey-help">点击输入框后按下组合键；<code>Esc</code> 取消。录制完成后点击“注册热键”检测冲突。</p>
    </section>

    <footer><span>停止按钮始终可用</span><span>•</span><span>系统权限由平台控制</span></footer>
  </section>
`;

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const actionMode = $("action-mode") as HTMLSelectElement;
const mouseOptions = $("mouse-options");
const keyboardOptions = $("keyboard-options");
const actionNote = $("action-note");
const permissionPill = $("permission-pill");
const permissionBox = $("permission-box");
const form = $("config-form") as HTMLFormElement;
const toggleButton = $("toggle-task") as HTMLButtonElement;
const stopButton = $("stop-task") as HTMLButtonElement;
const feedbackElement = $("feedback");
const hotkeyInput = $("hotkey") as HTMLInputElement;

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
    permissionBox.innerHTML = `<strong>可以开始</strong><span>当前平台允许发送鼠标和键盘事件。</span>`;
    return;
  }
  permissionPill.textContent = permission.status === "missing" ? "需要权限" : "不受支持";
  permissionPill.dataset.state = "warning";
  permissionBox.innerHTML = `<strong>${permission.status === "missing" ? "需要系统权限" : "当前平台不受支持"}</strong><span>${permission.reason}</span>${permission.status === "missing" ? '<button class="text-button" id="open-settings" type="button">打开系统设置</button>' : ""}`;
  document.getElementById("open-settings")?.addEventListener("click", async () => {
    try { await invoke("open_permission_settings"); setFeedback("已打开系统设置，请授权后重新检查。", false); } catch (error) { setFeedback(String(error), true); }
  });
}
function renderActionMode() {
  const keyboard = actionMode.value === "keyboard";
  mouseOptions.hidden = keyboard;
  keyboardOptions.hidden = !keyboard;
  mouseOptions.setAttribute("aria-hidden", String(keyboard));
  keyboardOptions.setAttribute("aria-hidden", String(!keyboard));
  mouseOptions.querySelectorAll("select, input").forEach((control) => {
    (control as HTMLInputElement | HTMLSelectElement).disabled = keyboard;
  });
  keyboardOptions.querySelectorAll("select, input").forEach((control) => {
    (control as HTMLInputElement | HTMLSelectElement).disabled = !keyboard;
  });
  actionNote.textContent = keyboard
    ? "键盘模式会重复发送完整的按下/释放事件，不会把键位保持按下。"
    : "鼠标模式开启后，每次点击都会读取当前鼠标位置，移动鼠标即可改变点击位置。";
}

function buildConfig(): ClickConfig {
  const interval = Number(($("interval") as HTMLInputElement).value);
  const limit = Number(($("click-limit") as HTMLInputElement).value);
  const maxDuration = Number(($("max-duration") as HTMLInputElement).value);
  const action: ClickConfig["action"] = actionMode.value === "keyboard"
    ? { mode: "keyboard", key: ($("keyboard-key") as HTMLSelectElement).value }
    : { mode: "mouse", button: ($("mouse-button") as HTMLSelectElement).value as "left" | "right" };
  return {
    action,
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
  if (hotkeyCaptureActive || Date.now() < hotkeyCaptureGuardUntil || hotkeyPressed) return;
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

function hotkeyKeyName(event: KeyboardEvent): string | null {
  if (event.key.length === 1 && /^[a-z0-9]$/i.test(event.key)) return event.key.toUpperCase();
  const names: Record<string, string> = {
    Space: "Space",
    Enter: "Enter",
    Tab: "Tab",
    Backspace: "Backspace",
    Escape: "Escape",
    ArrowLeft: "ArrowLeft",
    ArrowRight: "ArrowRight",
    ArrowUp: "ArrowUp",
    ArrowDown: "ArrowDown",
  };
  if (names[event.code]) return names[event.code];
  return /^F(?:[1-9]|1[0-2])$/.test(event.key) ? event.key : null;
}

function captureHotkey(event: KeyboardEvent): string | null {
  const key = hotkeyKeyName(event);
  if (!key) return null;
  const isMac = /Mac|iPhone|iPad/.test(navigator.userAgent);
  const modifiers: string[] = [];
  if (isMac) {
    if (event.metaKey) modifiers.push("CommandOrControl");
    if (event.ctrlKey) modifiers.push("Control");
  } else if (event.ctrlKey) {
    modifiers.push("CommandOrControl");
  }
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");
  if (modifiers.length === 0 && !/^F(?:[1-9]|1[0-2])$/.test(key)) return null;
  return [...modifiers, key].join("+");
}

function endHotkeyCapture(value?: string) {
  if (!hotkeyCaptureActive) return;
  hotkeyCaptureActive = false;
  hotkeyCaptureGuardUntil = Date.now() + 300;
  delete hotkeyInput.dataset.capturing;
  hotkeyInput.setAttribute("aria-label", "全局热键，点击后按下组合键录制");
  hotkeyInput.value = value ?? hotkeyBeforeCapture;
}

function beginHotkeyCapture() {
  if (hotkeyCaptureActive) return;
  hotkeyCaptureActive = true;
  hotkeyBeforeCapture = hotkeyInput.value.trim() || hotkey;
  hotkeyInput.dataset.capturing = "true";
  hotkeyInput.setAttribute("aria-label", "正在录制全局热键");
  hotkeyInput.value = "按下组合键…";
  setFeedback("正在录制热键；按 Esc 取消。", false);
}

async function registerHotkey() {
  if (hotkeyCaptureActive) {
    endHotkeyCapture();
    return;
  }
  const next = hotkeyInput.value.trim();
  if (!next) { setFeedback("请先录制一个全局热键。", true); return; }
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
hotkeyInput.addEventListener("focus", beginHotkeyCapture);
hotkeyInput.addEventListener("click", beginHotkeyCapture);
hotkeyInput.addEventListener("blur", () => {
  if (!hotkeyCaptureActive) return;
  endHotkeyCapture();
  setFeedback("已取消热键录制。", false);
});
hotkeyInput.addEventListener("keydown", (event) => {
  if (!hotkeyCaptureActive) return;
  event.preventDefault();
  event.stopPropagation();
  if (event.key === "Escape") {
    endHotkeyCapture();
    hotkeyInput.blur();
    setFeedback("已取消热键录制。", false);
    return;
  }
  if (event.repeat || ["Shift", "Control", "Meta", "Alt", "AltGraph"].includes(event.key)) return;
  const captured = captureHotkey(event);
  if (!captured) {
    setFeedback("请按包含修饰键的组合，或使用 F1–F12。", true);
    return;
  }
  endHotkeyCapture(captured);
  hotkeyInput.blur();
  setFeedback(`已录制 ${captured}；点击“注册热键”应用。`, false);
});
actionMode.addEventListener("change", renderActionMode);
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

renderActionMode();
renderPermission();
renderStatus();
