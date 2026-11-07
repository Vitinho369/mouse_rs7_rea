// Mouse RS7 Controller - Frontend Application Logic

// Tauri dynamic invoke wrapper
function getTauriInvoke() {
  if (window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.invoke === "function") {
    return window.__TAURI__.core.invoke;
  }
  if (window.__TAURI_INTERNALS__ && typeof window.__TAURI_INTERNALS__.invoke === "function") {
    return window.__TAURI_INTERNALS__.invoke;
  }
  return null;
}

async function invoke(cmd, args = {}) {
  const inv = getTauriInvoke();
  if (inv) {
    try {
      return await inv(cmd, args);
    } catch (e) {
      console.error(`[TAURI INVOKE ERROR] ${cmd}:`, e);
      throw e;
    }
  }
  return mockInvoke(cmd, args);
}

// Local Application State - Starts disconnected until hardware is detected
let currentStatus = {
  is_connected: false,
  connection_type: "Disconnected",
  connection_name: "Desconectado",
  battery_percentage: 0,
  is_charging: false,
  firmware_version: "--",
  receiver_version: "--",
  active_dpi: 1600,
  active_dpi_index: 2,
  report_rate_hz: 1000,
  debounce_time_ms: 4,
  is_simulation: false,
  last_packet_hex: "",
};

let currentProfile = {
  name: "Perfil 1 (Gamer)",
  debounce_time_ms: 4,
  report_rate_hz: 1000,
  active_dpi_stage: 2,
  dpi_stages: [
    { index: 1, dpi: 800, color: "#FF0000", enabled: true },
    { index: 2, dpi: 1600, color: "#0000FF", enabled: true },
    { index: 3, dpi: 3200, color: "#00FF00", enabled: true },
    { index: 4, dpi: 6400, color: "#FFFF00", enabled: true },
    { index: 5, dpi: 12000, color: "#00FFFF", enabled: true },
    { index: 6, dpi: 26000, color: "#FF00FF", enabled: true },
  ],
  buttons: [
    { id: 1, name: "Botão 1", action_type: 1, action_code: 0x0120, description: "Clique Esquerdo" },
    { id: 2, name: "Botão 2", action_type: 1, action_code: 0x0220, description: "Clique Direito" },
    { id: 3, name: "Botão 3", action_type: 1, action_code: 0x0420, description: "Clique Central" },
    { id: 4, name: "Botão 4", action_type: 1, action_code: 0x0820, description: "Avançar" },
    { id: 5, name: "Botão 5", action_type: 1, action_code: 0x1020, description: "Voltar" },
    { id: 6, name: "Botão 6", action_type: 2, action_code: 0x5521, description: "Ciclar DPI" },
    { id: 7, name: "Botão 7", action_type: 3, action_code: 0x0321, description: "Ciclar Taxa de Relatório" },
    { id: 8, name: "Botão 8", action_type: 4, action_code: 0x0000, description: "Troca de Perfil" },
  ],
  sensor: {
    lod_high: false,
    ripple_control: false,
    angle_snap: false,
    motion_sync: true,
  },
  sleep_time_min: 5,
};

let currentEditingStage = 2; // stage index 1-based
let currentEditingButton = 1;
let macrosList = [];
let activeMacroId = null;
let isRecording = false;
let recordStartTime = 0;

// Initialize
document.addEventListener("DOMContentLoaded", async () => {
  setupTabs();
  setupDpiControls();
  setupButtonControls();
  setupMacroControls();
  setupProtocolControls();
  setupSettingsControls();

  // Setup refresh button on disconnected banner
  const btnRefresh = document.getElementById("btnRefreshDevice");
  if (btnRefresh) {
    btnRefresh.addEventListener("click", async () => {
      btnRefresh.textContent = "🔄 Verificando...";
      await pollDeviceStatus();
      setTimeout(() => {
        btnRefresh.textContent = "🔄 Verificar Novamente";
      }, 600);
    });
  }

  await setupEventListener();
  await loadInitialState();

  // Reactive periodic poll every 1.5s
  setInterval(pollDeviceStatus, 1500);
});

async function setupEventListener() {
  if (window.__TAURI__ && window.__TAURI__.event && window.__TAURI__.event.listen) {
    try {
      await window.__TAURI__.event.listen("device-status-changed", (event) => {
        if (event && event.payload) {
          applyDeviceStatus(event.payload);
        }
      });
      console.log("[TAURI] Ouvinte de eventos registrado com sucesso.");
    } catch (e) {
      console.warn("[TAURI] Falha ao registrar ouvinte de eventos:", e);
    }
  }
}

async function loadInitialState() {
  try {
    const status = await invoke("get_device_status");
    if (status) applyDeviceStatus(status);
    const prof = await invoke("get_current_profile");
    if (prof) currentProfile = prof;
    const macros = await invoke("get_macros");
    if (macros) macrosList = macros;
  } catch (err) {
    console.warn("Usando estado local de inicialização:", err);
  }
  updateUI();
}

function applyDeviceStatus(status) {
  const prevConnected = currentStatus.is_connected;
  currentStatus = status;
  updateHeaderWidget();
  updateOverviewTab();
  updateProtocolTab();

  if (prevConnected !== status.is_connected) {
    if (status.is_connected) {
      showToast(`Mouse RS7 conectado via ${status.connection_name}!`);
      logProtocol(`[HARDWARE CONECTADO] ${status.connection_name} | Bateria: ${status.battery_percentage}% | FW: ${status.firmware_version}`);
    } else {
      showToast("Mouse RS7 desconectado.");
      logProtocol(`[HARDWARE DESCONECTADO] Dispositivo desconectado.`);
    }
  }
}

async function pollDeviceStatus() {
  try {
    const status = await invoke("get_device_status");
    if (status) {
      applyDeviceStatus(status);
    }
  } catch (e) {
    // Keep background polling quiet
  }
}

// UI Updating
function updateUI() {
  updateHeaderWidget();
  updateOverviewTab();
  updateDpiTab();
  updateButtonsTab();
  updateMacrosTab();
  updateProtocolTab();
}

function updateHeaderWidget() {
  const connDot = document.getElementById("connDot");
  const connIcon = document.getElementById("connIcon");
  const connName = document.getElementById("connName");
  const batteryPercent = document.getElementById("batteryPercent");
  const batteryFill = document.getElementById("batteryFill");
  const batteryWidget = document.getElementById("batteryWidget");
  const chargeIcon = document.getElementById("chargeIcon");
  const batteryStatusSub = document.getElementById("batteryStatusSub");
  const disconnectedBanner = document.getElementById("disconnectedBanner");
  const cardHwStatus = document.getElementById("cardHwStatus");

  // Connection Badge & Banner
  if (currentStatus.is_connected) {
    connDot.className = "status-dot online";
    connName.textContent = currentStatus.connection_name;
    if (currentStatus.connection_type.includes("Usb")) {
      connIcon.textContent = "🔌";
    } else if (currentStatus.connection_type.includes("Bluetooth")) {
      connIcon.textContent = "🔵";
    } else {
      connIcon.textContent = "📶";
    }
    if (disconnectedBanner) disconnectedBanner.style.display = "none";
    if (cardHwStatus) {
      cardHwStatus.textContent = "Hardware Conectado";
      cardHwStatus.style.borderColor = "var(--accent-green)";
      cardHwStatus.style.color = "var(--accent-green)";
    }
  } else {
    connDot.className = "status-dot offline";
    connIcon.textContent = "❌";
    connName.textContent = "Desconectado";
    if (disconnectedBanner) disconnectedBanner.style.display = "flex";
    if (cardHwStatus) {
      cardHwStatus.textContent = "Dispositivo Desconectado";
      cardHwStatus.style.borderColor = "var(--accent-red)";
      cardHwStatus.style.color = "var(--accent-red)";
    }
  }

  // Telemetry widget in Tab 1
  const telemetryConn = document.getElementById("telemetryConn");
  if (telemetryConn) {
    telemetryConn.textContent = currentStatus.is_connected ? currentStatus.connection_name : "Desconectado";
    telemetryConn.style.color = currentStatus.is_connected ? "var(--accent-green)" : "var(--accent-red)";
  }

  // Battery representation
  const batteryBody = batteryWidget.querySelector(".battery-body");
  if (currentStatus.is_connected) {
    const pct = currentStatus.battery_percentage;
    batteryPercent.textContent = `${pct}%`;
    batteryFill.style.width = `${pct}%`;

    if (pct > 50) {
      batteryFill.style.background = "linear-gradient(90deg, #00ff88, #20c997)";
    } else if (pct > 20) {
      batteryFill.style.background = "linear-gradient(90deg, #ffb703, #fb8500)";
    } else {
      batteryFill.style.background = "linear-gradient(90deg, #ff3366, #d90429)";
    }

    if (currentStatus.is_charging) {
      chargeIcon.style.display = "block";
      batteryBody.classList.add("charging");
      batteryStatusSub.textContent = "Carregando...";
    } else {
      chargeIcon.style.display = "none";
      batteryBody.classList.remove("charging");
      batteryStatusSub.textContent = "Bateria Normal";
    }
  } else {
    // Reactive: Disconnected mouse clears fixed values
    batteryPercent.textContent = "--%";
    batteryFill.style.width = "0%";
    chargeIcon.style.display = "none";
    batteryBody.classList.remove("charging");
    batteryStatusSub.textContent = "Desconectado";
  }

  // Circular gauge and horizontal bar on Tab 1
  const gaugePct = document.getElementById("gaugePct");
  const gaugeStatus = document.getElementById("gaugeStatusText");
  const batteryBarProgress = document.getElementById("batteryBarProgress");

  if (currentStatus.is_connected) {
    const pct = currentStatus.battery_percentage;
    if (gaugePct) gaugePct.textContent = `${pct}%`;
    if (gaugeStatus) gaugeStatus.textContent = currentStatus.is_charging ? "Carregando via USB" : "Operando em Bateria";
    if (batteryBarProgress) batteryBarProgress.style.width = `${pct}%`;
  } else {
    if (gaugePct) gaugePct.textContent = "--%";
    if (gaugeStatus) gaugeStatus.textContent = "Dispositivo Desconectado";
    if (batteryBarProgress) batteryBarProgress.style.width = "0%";
  }
}

function updateOverviewTab() {
  document.getElementById("infoConn").textContent = currentStatus.is_connected 
    ? currentStatus.connection_name 
    : "Desconectado";

  document.getElementById("infoBattery").textContent = currentStatus.is_connected
    ? `${currentStatus.battery_percentage}% (${currentStatus.is_charging ? "Carregando" : "Autonomia Normal"})`
    : "Indisponível (Desconectado)";

  document.getElementById("infoCharging").textContent = currentStatus.is_connected
    ? (currentStatus.is_charging ? "Sim (Cabo Conectado)" : "Não (Bateria)")
    : "Não";

  document.getElementById("infoActiveDpi").textContent = currentStatus.is_connected
    ? `${currentStatus.active_dpi} DPI (Estágio ${currentStatus.active_dpi_index})`
    : `${currentStatus.active_dpi} DPI (Offline)`;

  document.getElementById("infoReportRate").textContent = currentStatus.is_connected
    ? `${currentStatus.report_rate_hz} Hz`
    : `${currentStatus.report_rate_hz} Hz (Offline)`;

  document.getElementById("infoDebounce").textContent = currentStatus.is_connected
    ? `${currentStatus.debounce_time_ms} ms`
    : `${currentStatus.debounce_time_ms} ms (Offline)`;

  const fwMouse = document.getElementById("infoFwMouse");
  if (fwMouse) fwMouse.textContent = currentStatus.is_connected ? (currentStatus.firmware_version || "Detectado") : "--";

  const fwRec = document.getElementById("infoFwReceiver");
  if (fwRec) fwRec.textContent = currentStatus.is_connected ? (currentStatus.receiver_version || "Detectado") : "--";
}

function updateDpiTab() {
  // Render Stages
  const container = document.getElementById("dpiStagesList");
  container.innerHTML = "";

  currentProfile.dpi_stages.forEach((stage) => {
    const isEditing = stage.index === currentEditingStage;
    const isActive = stage.index === currentProfile.active_dpi_stage;

    const item = document.createElement("div");
    item.className = `dpi-stage-item ${isEditing ? "active" : ""}`;
    item.innerHTML = `
      <div class="dpi-stage-left">
        <span class="stage-color-dot" style="background-color: ${stage.color};"></span>
        <span class="stage-name">Estágio ${stage.index} ${isActive ? "(Ativo no Mouse)" : ""}</span>
      </div>
      <div class="stage-val">${stage.dpi} DPI</div>
    `;

    item.addEventListener("click", () => {
      currentEditingStage = stage.index;
      updateDpiTab();
    });

    item.addEventListener("dblclick", () => {
      currentProfile.active_dpi_stage = stage.index;
      currentStatus.active_dpi = stage.dpi;
      currentStatus.active_dpi_index = stage.index;
      showToast(`Estágio ${stage.index} ativado (${stage.dpi} DPI)`);
      updateUI();
    });

    container.appendChild(item);
  });

  // Editor controls for currently selected stage
  const currentStage = currentProfile.dpi_stages.find((s) => s.index === currentEditingStage) || currentProfile.dpi_stages[0];
  document.getElementById("currentEditingStageText").textContent = `Estágio ${currentStage.index}`;
  document.getElementById("dpiSlider").value = currentStage.dpi;
  document.getElementById("dpiNumberInput").value = currentStage.dpi;
  document.getElementById("dpiColorInput").value = currentStage.color;
  document.getElementById("dpiColorHex").textContent = currentStage.color;

  // Polling rate pills
  document.querySelectorAll("#reportRatePills .pill-btn").forEach((btn) => {
    const rate = parseInt(btn.getAttribute("data-rate"));
    if (rate === currentProfile.report_rate_hz) {
      btn.classList.add("active");
    } else {
      btn.classList.remove("active");
    }
  });

  // Debounce
  document.getElementById("debounceSlider").value = currentProfile.debounce_time_ms;
  document.getElementById("debounceValText").textContent = `${currentProfile.debounce_time_ms} ms`;

  // Sensors
  document.getElementById("chkLodHigh").checked = currentProfile.sensor.lod_high;
  document.getElementById("chkMotionSync").checked = currentProfile.sensor.motion_sync;
  document.getElementById("chkRipple").checked = currentProfile.sensor.ripple_control;
  document.getElementById("chkAngleSnap").checked = currentProfile.sensor.angle_snap;
}

function updateButtonsTab() {
  // Update pin active state
  document.querySelectorAll(".btn-pin").forEach((pin) => {
    const id = parseInt(pin.getAttribute("data-id"));
    if (id === currentEditingButton) {
      pin.classList.add("active");
    } else {
      pin.classList.remove("active");
    }
  });

  const btn = currentProfile.buttons.find((b) => b.id === currentEditingButton) || currentProfile.buttons[0];
  document.getElementById("btnEditorTitle").textContent = `Configuração: ${btn.name} (${btn.description})`;
  
  const hexCode = `0x${btn.action_code.toString(16).padStart(4, "0")}`;
  const select = document.getElementById("btnActionTypeSelect");
  select.value = hexCode;

  // Left click lock warning
  const lockNotice = document.getElementById("leftBtnLockNotice");
  lockNotice.style.display = btn.id === 1 ? "block" : "none";

  // Summary table
  const tbody = document.getElementById("buttonsTableBody");
  tbody.innerHTML = "";
  currentProfile.buttons.forEach((b) => {
    const tr = document.createElement("tr");
    tr.style.cursor = "pointer";
    if (b.id === currentEditingButton) {
      tr.style.background = "rgba(0, 210, 255, 0.1)";
    }
    tr.innerHTML = `
      <td><strong>${b.id}</strong></td>
      <td>${b.name}</td>
      <td>${b.description}</td>
      <td><code>0x${b.action_code.toString(16).padStart(4, "0").toUpperCase()}</code></td>
    `;
    tr.addEventListener("click", () => {
      currentEditingButton = b.id;
      updateButtonsTab();
    });
    tbody.appendChild(tr);
  });
}

function updateMacrosTab() {
  const container = document.getElementById("macroListContainer");
  container.innerHTML = "";

  if (macrosList.length === 0) {
    container.innerHTML = `<p class="description" style="padding: 10px;">Nenhuma macro cadastrada. Clique em "+ Nova Macro".</p>`;
    return;
  }

  if (!activeMacroId && macrosList.length > 0) {
    activeMacroId = macrosList[0].id;
  }

  macrosList.forEach((m) => {
    const isActive = m.id === activeMacroId;
    const card = document.createElement("div");
    card.className = `macro-card ${isActive ? "active" : ""}`;
    card.innerHTML = `
      <div class="macro-card-info">
        <h4>${m.name}</h4>
        <p>${m.items.length} eventos | ${m.loop_mode === 0 ? `${m.play_times}x` : "Loop ativo"}</p>
      </div>
      <span class="badge">${m.items.length} Ações</span>
    `;
    card.addEventListener("click", () => {
      activeMacroId = m.id;
      updateMacrosTab();
    });
    container.appendChild(card);
  });

  // Current active macro in editor
  const activeMacro = macrosList.find((m) => m.id === activeMacroId);
  if (activeMacro) {
    document.getElementById("macroEditorTitle").textContent = `Editando: ${activeMacro.name}`;
    document.getElementById("macroNameInput").value = activeMacro.name;
    document.getElementById("macroLoopMode").value = activeMacro.loop_mode;
    document.getElementById("macroLoopTimes").value = activeMacro.play_times;

    const tbody = document.getElementById("macroEventsBody");
    tbody.innerHTML = "";

    activeMacro.items.forEach((item, idx) => {
      const tr = document.createElement("tr");
      let typeLabel = "Tecla";
      if (item.item_type === 1) typeLabel = "KeyDown";
      else if (item.item_type === 2) typeLabel = "KeyUp";
      else if (item.item_type === 3) typeLabel = "MouseDown";
      else if (item.item_type === 4) typeLabel = "MouseUp";
      else if (item.item_type === 5) typeLabel = "Delay";

      tr.innerHTML = `
        <td>${idx + 1}</td>
        <td><span class="badge">${typeLabel}</span></td>
        <td>${item.desc}</td>
        <td>${item.value}</td>
        <td>${item.timestamp}ms</td>
        <td>
          <button class="btn btn-secondary btn-sm" onclick="removeMacroItem(${idx})">✕</button>
        </td>
      `;
      tbody.appendChild(tr);
    });
  }
}

function updateProtocolTab() {
  const box = document.getElementById("lastPacketBox");
  box.textContent = currentStatus.last_packet_hex || "00 55 08 A5 04 04 00 00 00 00 00 00 00 00 00 00 ... [65 Bytes]";
}

// Setup Event Listeners
function setupTabs() {
  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      document.querySelectorAll(".tab-btn").forEach((b) => b.classList.remove("active"));
      document.querySelectorAll(".tab-pane").forEach((p) => p.classList.remove("active"));

      btn.classList.add("active");
      const targetId = btn.getAttribute("data-tab");
      document.getElementById(targetId).classList.add("active");
    });
  });
}

function setupDpiControls() {
  const slider = document.getElementById("dpiSlider");
  const num = document.getElementById("dpiNumberInput");
  const colorInput = document.getElementById("dpiColorInput");
  const colorHex = document.getElementById("dpiColorHex");

  slider.addEventListener("input", (e) => {
    const val = parseInt(e.target.value);
    num.value = val;
    updateStageDpi(val);
  });

  num.addEventListener("change", (e) => {
    let val = parseInt(e.target.value);
    val = Math.max(50, Math.min(26000, val));
    slider.value = val;
    num.value = val;
    updateStageDpi(val);
  });

  colorInput.addEventListener("input", (e) => {
    colorHex.textContent = e.target.value.toUpperCase();
    const stage = currentProfile.dpi_stages.find((s) => s.index === currentEditingStage);
    if (stage) {
      stage.color = e.target.value.toUpperCase();
      updateDpiTab();
    }
  });

  // Polling rate pills
  document.querySelectorAll("#reportRatePills .pill-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const rate = parseInt(btn.getAttribute("data-rate"));
      currentProfile.report_rate_hz = rate;
      currentStatus.report_rate_hz = rate;
      showToast(`Taxa de Relatório definida para ${rate} Hz`);
      updateDpiTab();
    });
  });

  // Debounce slider
  document.getElementById("debounceSlider").addEventListener("input", (e) => {
    const ms = parseInt(e.target.value);
    currentProfile.debounce_time_ms = ms;
    currentStatus.debounce_time_ms = ms;
    document.getElementById("debounceValText").textContent = `${ms} ms`;
  });

  // Sensor checkboxes
  document.getElementById("chkLodHigh").addEventListener("change", (e) => {
    currentProfile.sensor.lod_high = e.target.checked;
  });
  document.getElementById("chkMotionSync").addEventListener("change", (e) => {
    currentProfile.sensor.motion_sync = e.target.checked;
  });
  document.getElementById("chkRipple").addEventListener("change", (e) => {
    currentProfile.sensor.ripple_control = e.target.checked;
  });
  document.getElementById("chkAngleSnap").addEventListener("change", (e) => {
    currentProfile.sensor.angle_snap = e.target.checked;
  });
  // Set active stage button
  const btnActiveDpi = document.getElementById("btnSetActiveDpiStage");
  if (btnActiveDpi) {
    btnActiveDpi.addEventListener("click", async () => {
      currentProfile.active_dpi_stage = currentEditingStage;
      const stage = currentProfile.dpi_stages.find((s) => s.index === currentEditingStage);
      if (stage) {
        currentStatus.active_dpi = stage.dpi;
        currentStatus.active_dpi_index = stage.index;
      }
      showToast(`Estágio ${currentEditingStage} definido como ativo (${stage ? stage.dpi : ''} DPI)`);
      updateDpiTab();
      await applyCurrentProfile();
    });
  }

  // Apply DPI button
  const btnApplyDpi = document.getElementById("btnApplyDpiSettings");
  if (btnApplyDpi) {
    btnApplyDpi.addEventListener("click", async () => {
      currentProfile.active_dpi_stage = currentEditingStage;
      const stage = currentProfile.dpi_stages.find((s) => s.index === currentEditingStage);
      if (stage) {
        currentStatus.active_dpi = stage.dpi;
        currentStatus.active_dpi_index = stage.index;
      }
      await applyCurrentProfile();
    });
  }
}

async function applyCurrentProfile() {
  try {
    const res = await invoke("apply_profile", { profile: currentProfile });
    showToast(res || "Configurações gravadas com sucesso no hardware!");
    logProtocol(`[HID WRITE] Perfil "${currentProfile.name}" aplicado no mouse com sucesso.`);
    
    // Refresh status to confirm hardware state
    const status = await invoke("get_device_status");
    if (status) applyDeviceStatus(status);
    updateUI();
  } catch (e) {
    showToast(`Erro ao aplicar: ${e}`);
    logProtocol(`[HID ERROR] Falha ao gravar no mouse: ${e}`);
  }
}

function updateStageDpi(dpiVal) {
  const stage = currentProfile.dpi_stages.find((s) => s.index === currentEditingStage);
  if (stage) {
    stage.dpi = dpiVal;
    if (stage.index === currentProfile.active_dpi_stage) {
      currentStatus.active_dpi = dpiVal;
    }
    updateDpiTab();
  }
}

function setupButtonControls() {
  document.querySelectorAll(".btn-pin").forEach((pin) => {
    pin.addEventListener("click", () => {
      currentEditingButton = parseInt(pin.getAttribute("data-id"));
      updateButtonsTab();
    });
  });

  document.getElementById("btnSaveMapping").addEventListener("click", async () => {
    const select = document.getElementById("btnActionTypeSelect");
    const code = parseInt(select.value);
    const desc = select.options[select.selectedIndex].text;

    const btn = currentProfile.buttons.find((b) => b.id === currentEditingButton);
    if (btn) {
      btn.action_code = code;
      btn.description = desc;
      const highByte = (code >> 8) & 0xFF;
      btn.action_type = highByte === 0x20 ? 1 : highByte === 0x21 ? 2 : highByte === 0x24 ? 4 : 3;
      showToast(`${btn.name} configurado para "${desc}"`);
      updateButtonsTab();
      await applyCurrentProfile();
    }
  });
}

function setupMacroControls() {
  document.getElementById("btnNewMacro").addEventListener("click", () => {
    const newId = `macro_${Date.now()}`;
    const newMacro = {
      id: newId,
      name: `Nova Macro ${macrosList.length + 1}`,
      play_times: 1,
      delay_type: 0,
      delay_time: 10,
      loop_mode: 0,
      items: [],
    };
    macrosList.push(newMacro);
    activeMacroId = newId;
    updateMacrosTab();
  });

  document.getElementById("btnSaveMacro").addEventListener("click", async () => {
    const activeMacro = macrosList.find((m) => m.id === activeMacroId);
    if (activeMacro) {
      activeMacro.name = document.getElementById("macroNameInput").value;
      activeMacro.loop_mode = parseInt(document.getElementById("macroLoopMode").value);
      activeMacro.play_times = parseInt(document.getElementById("macroLoopTimes").value);

      try {
        await invoke("save_macro", { macroDef: activeMacro });
      } catch (e) {}

      showToast(`Macro "${activeMacro.name}" salva com sucesso!`);
      updateMacrosTab();
    }
  });

  document.getElementById("btnDeleteMacro").addEventListener("click", async () => {
    if (confirm("Deseja realmente remover esta macro?")) {
      try {
        await invoke("delete_macro", { id: activeMacroId });
      } catch (e) {}

      macrosList = macrosList.filter((m) => m.id !== activeMacroId);
      activeMacroId = macrosList.length > 0 ? macrosList[0].id : null;
      showToast("Macro removida");
      updateMacrosTab();
    }
  });

  // Recording
  const btnRecord = document.getElementById("btnRecordMacro");
  btnRecord.addEventListener("click", () => {
    const activeMacro = macrosList.find((m) => m.id === activeMacroId);
    if (!activeMacro) return;

    if (!isRecording) {
      isRecording = true;
      recordStartTime = Date.now();
      btnRecord.textContent = "⏹ Parar Gravação";
      btnRecord.classList.add("recording");
      showToast("Pressione as teclas do teclado para gravar os eventos...");

      window.addEventListener("keydown", handleRecordKey);
      window.addEventListener("keyup", handleRecordKeyUp);
    } else {
      isRecording = false;
      btnRecord.textContent = "● Gravar Teclas";
      btnRecord.classList.remove("recording");
      window.removeEventListener("keydown", handleRecordKey);
      window.removeEventListener("keyup", handleRecordKeyUp);
      showToast("Gravação finalizada!");
      updateMacrosTab();
    }
  });

  document.getElementById("btnAddDelayEvent").addEventListener("click", () => {
    const activeMacro = macrosList.find((m) => m.id === activeMacroId);
    if (activeMacro) {
      const delay = prompt("Digite o tempo de atraso em milissegundos:", "50");
      if (delay) {
        const val = parseInt(delay) || 50;
        activeMacro.items.push({
          index: activeMacro.items.length,
          item_type: 5,
          value: val,
          timestamp: val,
          desc: `Delay: ${val}ms`,
        });
        updateMacrosTab();
      }
    }
  });

  document.getElementById("btnAddMouseEvent").addEventListener("click", () => {
    const activeMacro = macrosList.find((m) => m.id === activeMacroId);
    if (activeMacro) {
      activeMacro.items.push({
        index: activeMacro.items.length,
        item_type: 3,
        value: 1,
        timestamp: 25,
        desc: "MouseDown: Botão 1",
      });
      activeMacro.items.push({
        index: activeMacro.items.length,
        item_type: 4,
        value: 1,
        timestamp: 25,
        desc: "MouseUp: Botão 1",
      });
      updateMacrosTab();
    }
  });

  document.getElementById("btnClearEvents").addEventListener("click", () => {
    const activeMacro = macrosList.find((m) => m.id === activeMacroId);
    if (activeMacro) {
      activeMacro.items = [];
      updateMacrosTab();
    }
  });
}

function handleRecordKey(e) {
  const activeMacro = macrosList.find((m) => m.id === activeMacroId);
  if (!activeMacro) return;

  const elapsed = Date.now() - recordStartTime;
  activeMacro.items.push({
    index: activeMacro.items.length,
    item_type: 1,
    value: e.keyCode,
    timestamp: Math.min(elapsed, 500),
    desc: `KeyDown: ${e.key.toUpperCase()}`,
  });
  updateMacrosTab();
}

function handleRecordKeyUp(e) {
  const activeMacro = macrosList.find((m) => m.id === activeMacroId);
  if (!activeMacro) return;

  const elapsed = Date.now() - recordStartTime;
  activeMacro.items.push({
    index: activeMacro.items.length,
    item_type: 2,
    value: e.keyCode,
    timestamp: Math.min(elapsed, 500),
    desc: `KeyUp: ${e.key.toUpperCase()}`,
  });
  updateMacrosTab();
}

window.removeMacroItem = function (index) {
  const activeMacro = macrosList.find((m) => m.id === activeMacroId);
  if (activeMacro) {
    activeMacro.items.splice(index, 1);
    updateMacrosTab();
  }
};

function setupProtocolControls() {
  document.getElementById("btnClearLogs").addEventListener("click", () => {
    document.getElementById("protocolLogConsole").innerHTML = "";
  });
}

function logProtocol(msg) {
  const consoleBox = document.getElementById("protocolLogConsole");
  const time = new Date().toLocaleTimeString();
  consoleBox.innerHTML += `[${time}] ${msg}<br/>`;
  consoleBox.scrollTop = consoleBox.scrollHeight;
}

function setupSettingsControls() {
  // Apply all
  document.getElementById("btnApplyAll").addEventListener("click", async () => {
    await applyCurrentProfile();
  });

  // Factory reset
  document.getElementById("btnFactoryReset").addEventListener("click", async () => {
    if (confirm("Tem certeza que deseja restaurar as configurações de fábrica do Mouse RS7?")) {
      try {
        const res = await invoke("factory_reset");
        showToast(res || "Padrões de fábrica restaurados");
        logProtocol("[FACTORY RESET] Comando 0x55 0x55 0xAA transmitido. Mouse reinicializado.");
        await loadInitialState();
      } catch (e) {
        showToast(`Erro ao restaurar: ${e}`);
      }
    }
  });

  // Export XML
  document.getElementById("btnExportXml").addEventListener("click", async () => {
    try {
      const xml = await invoke("export_profile_xml", { profile: currentProfile });
      downloadFile(`${currentProfile.name}.xml`, xml, "text/xml");
      showToast("Perfil XML exportado com sucesso!");
      logProtocol(`[EXPORT XML] Perfil salvo no formato RS7 1.2 XML.`);
    } catch (e) {
      showToast(`Erro na exportação XML: ${e}`);
    }
  });

  // Export JSON
  document.getElementById("btnExportJson").addEventListener("click", async () => {
    try {
      const json = await invoke("export_profile_json", { profile: currentProfile });
      downloadFile(`${currentProfile.name}.json`, json, "application/json");
      showToast("Perfil JSON exportado com sucesso!");
    } catch (e) {
      showToast(`Erro na exportação JSON: ${e}`);
    }
  });

  // Trigger Import
  const fileInput = document.getElementById("fileImportInput");
  document.getElementById("btnTriggerImport").addEventListener("click", () => {
    fileInput.click();
  });

  fileInput.addEventListener("change", (e) => {
    const file = e.target.files[0];
    if (!file) return;

    const reader = new FileReader();
    reader.onload = async (evt) => {
      const content = evt.target.result;
      try {
        let imported = null;
        if (file.name.endsWith(".xml")) {
          imported = await invoke("import_profile_xml", { xml: content });
        } else {
          imported = await invoke("import_profile_json", { json: content });
        }

        if (imported) {
          currentProfile = imported;
          showToast(`Perfil "${imported.name}" importado com sucesso!`);
          logProtocol(`[IMPORT] Perfil "${imported.name}" carregado de ${file.name}`);
          updateUI();
        }
      } catch (err) {
        showToast(`Erro ao importar arquivo: ${err}`);
      }
    };
    reader.readAsText(file);
    fileInput.value = "";
  });
}

function downloadFile(filename, text, mime) {
  const blob = new Blob([text], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

function showToast(message) {
  const toast = document.getElementById("toastNotification");
  toast.textContent = message;
  toast.classList.add("show");
  setTimeout(() => toast.classList.remove("show"), 3500);
}

function mockInvoke(cmd, args) {
  if (cmd === "get_device_status") return currentStatus;
  if (cmd === "get_current_profile") return currentProfile;
  if (cmd === "get_macros") return macrosList;
  if (cmd === "apply_profile") {
    if (!currentStatus.is_connected) {
      throw new Error("Mouse RS7 desconectado. Conecte o cabo USB ou receptor 2.4 GHz para persistir as configurações no hardware.");
    }
    return "Configurações aplicadas com sucesso no hardware.";
  }
  if (cmd === "factory_reset") {
    if (!currentStatus.is_connected) {
      throw new Error("Mouse RS7 desconectado. Conecte o dispositivo para restaurar padrões de fábrica.");
    }
    return "Padrões de fábrica restaurados com sucesso";
  }
  return null;
}

