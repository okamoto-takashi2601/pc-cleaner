const { invoke } = window.__TAURI__.core;
const $ = (id) => document.getElementById(id);

const I18N = {
  vi: {
    download: "Tải về",
    newVersion: (v) => `Có phiên bản mới ${v}`,
    tabMain: "Dọn dẹp",
    tabAbout: "Giới thiệu",
    aboutDesc: "Công cụ dọn rác và giải phóng RAM gọn nhẹ cho Windows.",
    author: "Tác giả",
    secClean: "Dọn dẹp",
    secRam: "Bộ nhớ RAM",
    secSettings: "Cài đặt",
    scan: "Quét",
    clean: "Dọn ngay",
    freeRam: "Giải phóng RAM",
    ramAuto: "Tự động giải phóng RAM khi dùng trên",
    ramHint: "Chỉ thu hồi RAM các tiến trình đang chạy mà không đóng chúng. Máy có thể chậm nhẹ lúc đầu khi các app nạp lại dữ liệu.",
    ageBefore: "Chỉ xóa file cũ hơn",
    days: "ngày",
    autoEvery: "Tự động dọn mỗi",
    autostart: "Khởi động cùng Windows (chạy ẩn ở khay hệ thống)",
    cleanHint: "Thùng rác không được dọn trong chế độ tự động. Mục có dấu * cần chạy bằng quyền admin, nếu không sẽ bỏ qua file không truy cập được.",
    lastRun: "Lần dọn gần nhất",
    scanning: "Đang quét...",
    cleaning: "Đang dọn...",
    canFree: "Có thể giải phóng",
    freed: "Đã giải phóng",
    error: "Lỗi",
    ramUsed: (u, t, p) => `Đang dùng ${u} / ${t} (${p}%)`,
    ramFreed: (b, n) => `Đã giải phóng ${b} từ ${n} tiến trình`,
    cat: {
      temp: "File tạm (Temp, Prefetch)",
      browser: "Cache trình duyệt (Chrome, Edge, Brave, Firefox)",
      thumbs: "Cache ảnh thu nhỏ",
      update: "Cache Windows Update",
      recycle: "Thùng rác (xóa hết, không lọc theo tuổi file)",
    },
  },
  ja: {
    download: "ダウンロード",
    newVersion: (v) => `新しいバージョン ${v} があります`,
    tabMain: "クリーンアップ",
    tabAbout: "概要",
    aboutDesc: "Windows 向けの軽量なクリーンアップ・メモリ解放ツールです。",
    author: "作者",
    secClean: "クリーンアップ",
    secRam: "メモリ (RAM)",
    secSettings: "設定",
    scan: "スキャン",
    clean: "今すぐ削除",
    freeRam: "RAMを解放",
    ramAuto: "メモリ使用率が次を超えたら自動解放",
    ramHint: "実行中のプロセスを終了せず、使用メモリのみ回収します。解放直後は、アプリがデータを再読み込みするため一時的に動作が少し重くなることがあります。",
    ageBefore: "次の日数より古いファイルのみ削除",
    days: "日",
    autoEvery: "自動クリーンアップの間隔",
    autostart: "Windows 起動時に実行 (タスクトレイで非表示)",
    cleanHint: "ごみ箱は自動モードでは空にしません。* の付いた項目は管理者権限が必要で、権限がない場合はアクセスできないファイルをスキップします。",
    lastRun: "前回のクリーンアップ",
    scanning: "スキャン中...",
    cleaning: "削除中...",
    canFree: "解放可能",
    freed: "解放しました",
    error: "エラー",
    ramUsed: (u, t, p) => `使用中 ${u} / ${t} (${p}%)`,
    ramFreed: (b, n) => `${n} 個のプロセスから ${b} を解放しました`,
    cat: {
      temp: "一時ファイル (Temp, Prefetch)",
      browser: "ブラウザーのキャッシュ (Chrome, Edge, Brave, Firefox)",
      thumbs: "サムネイルキャッシュ",
      update: "Windows Update キャッシュ",
      recycle: "ごみ箱 (期間に関係なくすべて削除)",
    },
  },
};

let settings;
let lang = "vi";
let lastSizes = [];
let statusKey = null;
let statusExtra = 0;

const t = () => I18N[lang];

const fmt = (b) => {
  if (b < 1024) return `${b} B`;
  const u = ["KB", "MB", "GB"];
  let i = -1;
  do { b /= 1024; i++; } while (b >= 1024 && i < u.length - 1);
  return `${b.toFixed(b >= 100 ? 0 : 1)} ${u[i]}`;
};

const selected = () => [...document.querySelectorAll("#cats input:checked")].map((i) => i.value);

async function persist() {
  settings = {
    ...settings,
    categories: selected(),
    min_age_days: Math.max(0, +$("age").value || 0),
    auto_enabled: $("auto").checked,
    interval_days: Math.max(1, +$("interval").value || 7),
    ram_auto: $("ramauto").checked,
    ram_threshold: Math.min(99, Math.max(50, +$("ramthr").value || 85)),
  };
  await invoke("save_settings", { settings });
}

function renderSizes() {
  document.querySelectorAll("#cats .size").forEach((el) => (el.textContent = ""));
  for (const r of lastSizes) {
    const el = document.querySelector(`#cats [data-id="${r.id}"] .size`);
    if (el) el.textContent = fmt(r.bytes);
  }
}

function renderStatus() {
  $("status").textContent = statusKey ? `${t()[statusKey]}${statusKey === "error" ? ": " : " "}${statusExtra}` : "";
  if (statusKey === "scanning" || statusKey === "cleaning") $("status").textContent = t()[statusKey];
}

function renderLastRun() {
  $("lastrun").textContent = settings.last_run
    ? `${t().lastRun}: ${new Date(settings.last_run * 1000).toLocaleString(lang === "ja" ? "ja-JP" : "vi-VN")}`
    : "";
}

function renderCats(cats) {
  $("cats").innerHTML = cats
    .map(
      (c) => `<li data-id="${c.id}"><label>
        <input type="checkbox" value="${c.id}" ${settings.categories.includes(c.id) ? "checked" : ""}>
        <span class="name">${t().cat[c.id]}${c.admin ? " *" : ""}</span><span class="size"></span>
      </label></li>`
    )
    .join("");
  renderSizes();
}

let cats = [];
let ramMsg = null;
let latest = null;
const RELEASES_API = "https://api.github.com/repos/okamoto-takashi2601/pc-cleaner-release/releases/latest";

const isNewer = (a, b) => {
  const [x, y] = [a, b].map((v) => v.replace(/^v/, "").split(".").map(Number));
  for (let i = 0; i < 3; i++) if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
  return false;
};

function renderUpdate() {
  $("update").hidden = !latest;
  if (latest) $("updatetext").textContent = t().newVersion(latest.tag);
}

async function checkUpdate(current) {
  try {
    const res = await fetch(RELEASES_API, { headers: { Accept: "application/vnd.github+json" } });
    if (!res.ok) return;
    const r = await res.json();
    latest = isNewer(r.tag_name, current) ? { tag: r.tag_name, url: r.html_url } : null;
    renderUpdate();
  } catch {}
}

function applyLang(l) {
  lang = l;
  document.documentElement.lang = l;
  document.querySelectorAll("[data-i18n]").forEach((el) => (el.textContent = t()[el.dataset.i18n]));
  const checked = new Set(selected());
  if (cats.length) {
    if (checked.size) settings.categories = [...checked];
    renderCats(cats);
  }
  renderStatus();
  renderLastRun();
  renderUpdate();
  refreshRam();
  if (ramMsg) $("ramstatus").textContent = t().ramFreed(...ramMsg);
}

async function run(cmd) {
  await persist();
  $("scan").disabled = $("clean").disabled = true;
  statusKey = cmd === "clean" ? "cleaning" : "scanning";
  renderStatus();
  try {
    lastSizes = await invoke(cmd);
    renderSizes();
    const total = lastSizes.reduce((n, r) => n + r.bytes, 0);
    statusKey = cmd === "clean" ? "freed" : "canFree";
    statusExtra = fmt(total);
    if (cmd === "clean") {
      settings = await invoke("get_settings");
      renderLastRun();
    }
  } catch (e) {
    statusKey = "error";
    statusExtra = e;
  } finally {
    renderStatus();
    $("scan").disabled = $("clean").disabled = false;
  }
}

async function refreshRam() {
  const m = await invoke("memory_status");
  $("ramfill").style.width = `${m.percent}%`;
  $("ramtext").textContent = t().ramUsed(fmt(m.total - m.avail), fmt(m.total), m.percent);
}

async function freeRam() {
  $("freeram").disabled = true;
  try {
    const r = await invoke("free_ram");
    ramMsg = [fmt(r.freed), r.processes];
    $("ramstatus").textContent = t().ramFreed(...ramMsg);
    await refreshRam();
  } finally {
    $("freeram").disabled = false;
  }
}

async function init() {
  const [c, s, autostart] = await Promise.all([
    invoke("list_categories"),
    invoke("get_settings"),
    invoke("get_autostart"),
  ]);
  cats = c;
  settings = s;
  $("age").value = s.min_age_days;
  $("auto").checked = s.auto_enabled;
  $("interval").value = s.interval_days;
  $("ramauto").checked = s.ram_auto;
  $("ramthr").value = s.ram_threshold;
  $("autostart").checked = autostart;

  const initial = s.lang || (navigator.language.startsWith("ja") ? "ja" : "vi");
  $("lang").value = initial;
  renderCats(cats);
  applyLang(initial);

  const version = await window.__TAURI__.app.getVersion();
  $("aboutname").textContent = `PC Cleaner v${version}`;
  $("updatebtn").onclick = () => window.__TAURI__.opener.openUrl(latest.url);
  checkUpdate(version);
  setInterval(() => checkUpdate(version), 6 * 3600 * 1000);
  document.querySelectorAll(".tabs button").forEach((b) => {
    b.onclick = () => {
      for (const o of document.querySelectorAll(".tabs button")) {
        const on = o === b;
        o.setAttribute("aria-selected", on);
        $(`tab-${o.dataset.tab}`).hidden = !on;
      }
    };
  });

  $("scan").onclick = () => run("scan");
  $("clean").onclick = () => run("clean");
  $("freeram").onclick = freeRam;
  for (const id of ["age", "auto", "interval", "ramauto", "ramthr"]) $(id).onchange = persist;
  $("cats").onchange = persist;
  $("autostart").onchange = (e) => invoke("set_autostart", { enabled: e.target.checked });
  $("lang").onchange = (e) => {
    applyLang(e.target.value);
    invoke("set_lang", { lang: e.target.value });
  };
  setInterval(() => !document.hidden && refreshRam(), 3000);
}

init();
