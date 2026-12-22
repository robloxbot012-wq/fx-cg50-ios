const csrf = document.querySelector('meta[name="csrf"]').content;
const $ = (id) => document.getElementById(id);
let ipaInitialized = false;
let jobRunning = false;

async function api(path, method = "GET", body = null) {
  const opts = { method, headers: { "X-CSRF-Token": csrf } };
  if (body !== null) {
    opts.headers["Content-Type"] = "application/json";
    opts.body = JSON.stringify(body);
  }
  const r = await fetch(path, opts);
  return { ok: r.ok, status: r.status, data: await r.json() };
}

async function loadDevices() {
  const { data } = await api("/api/devices");
  const sel = $("udid"), box = $("deviceBox"), prev = sel.value;
  sel.innerHTML = "";
  if (data.error) {
    box.className = "device-box warn";
    box.textContent = data.error;
    return;
  }
  if (!data.devices.length) {
    box.className = "device-box warn";
    box.textContent = "No iPhone detected. Plug in USB cable, unlock iPhone, and tap Trust This Computer.";
    return;
  }
  for (const d of data.devices) {
    const opt = document.createElement("option");
    opt.value = d.udid;
    opt.textContent = `${d.name} (iOS ${d.ios_version}, ${d.connection})${d.paired ? "" : " - Needs Trust"}`;
    sel.appendChild(opt);
  }
  if (prev && [...sel.options].some((o) => o.value === prev)) sel.value = prev;
  const active = data.devices.find((d) => d.udid === sel.value) || data.devices[0];
  box.className = active.paired ? "device-box ok" : "device-box warn";
  box.textContent = active.paired
    ? `Ready: ${active.name} · iOS ${active.ios_version} · ${active.connection} · UDID ${active.udid.slice(0, 12)}...`
    : `${active.name} detected (${active.connection}) · ${active.note || "Tap Trust on iPhone"}`;
}

async function loadAnisette() {
  const { data } = await api("/api/anisette");
  const el = $("aniHealth");
  el.innerHTML = "";
  for (const s of data.servers || []) {
    const span = document.createElement("span");
    span.className = `pill ${s.ok ? "ok" : "bad"}`;
    const host = s.url.replace(/^https?:\/\//, "");
    span.textContent = s.ok ? `${host} (${s.latency_ms}ms)` : `${host} (${s.detail})`;
    el.appendChild(span);
  }
}

async function send2fa(payload) {
  await api("/api/2fa", "POST", payload);
  $("twofaCode").value = "";
  pollStatus();
}

function render2fa(tf) {
  const card = $("twofaCard");
  if (!tf) { card.classList.add("hide"); return; }
  card.classList.remove("hide");
  const err = $("twofaErr");
  if (tf.lastError) { err.textContent = tf.lastError; err.classList.remove("hide"); }
  else { err.classList.add("hide"); }
  const sms = $("smsList");
  sms.innerHTML = "";
  for (const n of tf.numbers || []) {
    const b = document.createElement("button");
    b.type = "button"; b.className = "ghost";
    b.textContent = `SMS to ${n.numberWithDialCode}`;
    b.onclick = () => send2fa({ action: "send_sms", number_id: n.id });
    sms.appendChild(b);
  }
}

async function pollStatus() {
  const { data: s } = await api("/api/status");
  if (!ipaInitialized && s.default_ipa) {
    $("ipaPath").value = s.default_ipa;
    ipaInitialized = true;
  }
  jobRunning = s.status === "running" || s.status === "needs_2fa";
  $("installBtn").disabled = jobRunning;
  if (s.status !== "idle") {
    $("progressCard").classList.remove("hide");
    $("stageText").textContent = s.stage;
    $("pctText").textContent = `${s.percent}%`;
    $("barFill").style.width = `${s.percent}%`;
    $("serverTag").textContent = s.active_server ? `Active Anisette: ${s.active_server}` : "";
    $("logOut").textContent = (s.logs || []).join("\n");
    $("logOut").scrollTop = $("logOut").scrollHeight;
    $("okBox").classList.toggle("hide", s.status !== "succeeded");
    const err = $("errBox");
    if (s.error) { err.textContent = s.error; err.classList.remove("hide"); }
    else { err.classList.add("hide"); }
  }
  render2fa(s.status === "needs_2fa" ? s.two_factor : null);
}

$("aniMode").onchange = () => $("customAni").classList.toggle("hide", $("aniMode").value !== "custom");
$("togglePassBtn").onclick = () => {
  const p = $("applePass");
  const show = p.type === "password";
  p.type = show ? "text" : "password";
  $("togglePassBtn").textContent = show ? "Hide" : "Show";
};
$("refreshDevBtn").onclick = loadDevices;
$("resetAniBtn").onclick = async () => {
  await api("/api/reset-anisette", "POST", {});
  loadAnisette();
};
$("twofaSubmit").onclick = () => send2fa({ action: "submit_code", code: $("twofaCode").value.trim() });
$("twofaDevices").onclick = () => send2fa({ action: "send_to_devices" });
$("twofaResend").onclick = () => send2fa({ action: "resend" });
$("twofaCancel").onclick = () => send2fa({ action: "abort" });
$("twofaCode").onkeydown = (e) => { if (e.key === "Enter") $("twofaSubmit").click(); };

$("installForm").onsubmit = async (e) => {
  e.preventDefault();
  const udid = $("udid").value;
  if (!udid) { alert("Plug in your iPhone via USB first and click Refresh."); return; }
  const payload = {
    udid, ipa_path: $("ipaPath").value.trim(), apple_id: $("appleId").value.trim(),
    password: $("applePass").value, anisette_mode: $("aniMode").value,
    custom_anisette_url: $("customAni").value.trim() || null, revoke_certs: $("revokeCerts").checked,
  };
  $("applePass").value = "";
  const r = await api("/api/install", "POST", payload);
  if (!r.ok) { alert(r.data.error || "Failed to start installation"); }
  pollStatus();
};

loadDevices();
loadAnisette();
pollStatus();
setInterval(() => { if (!jobRunning) loadDevices(); }, 3500);
setInterval(pollStatus, 700);
