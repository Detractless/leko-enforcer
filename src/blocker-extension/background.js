// Background Service Worker: Pipeline Daemon Coordinator & Tab State Manager

import { AdapterRegistry } from "./adapters/registry.js";

const DAEMON_URL = "http://127.0.0.1:8765/api/evaluate";
const DAEMON_TIMEOUT_MS = 8000;
const registry = new AdapterRegistry();
registry.init();
// In-memory cache for recent evaluations (URL -> Result)
const decisionCache = new Map();
const inFlightRequests = new Map(); // URL -> Promise
const CACHE_TTL_MS = 60000; // 1 minute
const lastNavigatedUrls = new Map(); // tabId -> normalizedUrl
function normalizeUrl(rawUrl) {
  try {
    const u = new URL(rawUrl);
    return `${u.origin}${u.pathname}${u.search}`;
  } catch (e) { return (rawUrl || "").split("#")[0]; }
}
async function fetchImageAsBase64(imageUrl) {
  try {
    const res = await fetch(imageUrl);
    if (!res.ok) return null;
    const blob = await res.blob();
    return new Promise((resolve) => {
      const reader = new FileReader();
      reader.onloadend = () => resolve(reader.result);
      reader.onerror = () => resolve(null);
      reader.readAsDataURL(blob);
    });
  } catch (err) { return null; }
}
function shouldFetchImage(url, wordCount, hasImages) {
  if (!hasImages) return false;
  if (wordCount < 30) return true;
  try {
    const parsed = new URL(url);
    const host = parsed.hostname.toLowerCase();
    const path = parsed.pathname.toLowerCase();
    const mediaCues = ["video", "tube", "watch", "porn", "xxx", "hentai", "stream", "movie", "media"];
    if (mediaCues.some((cue) => host.includes(cue) || path.includes(cue))) {
      return true;
    }
  } catch (e) {}
  return false;
}
async function evaluateWithDaemon(payload) {
  if (!payload.force_evaluate) {
    const cached = decisionCache.get(payload.url);
    if (cached && (Date.now() - cached.timestamp < CACHE_TTL_MS)) {
      return cached.result;
    }
    if (inFlightRequests.has(payload.url)) {
      return inFlightRequests.get(payload.url);
    }
  }
  const exec = async () => {
    let imageB64 = null;
    const words = (payload.text || "").trim().split(/\s+/).filter(Boolean);
    const hasImages = Array.isArray(payload.images) && payload.images.length > 0;
    if (shouldFetchImage(payload.url, words.length, hasImages)) {
      imageB64 = await fetchImageAsBase64(payload.images[0]);
    }
    const body = {
      url: payload.url, title: payload.title, html: payload.html, text: payload.text,
      dom_method: payload.dom_method, page_type: payload.page_type || "webpage",
      chunks: payload.chunks || null, total_extracted: payload.total_extracted || 0,
      image_b64: imageB64, force_evaluate: Boolean(payload.force_evaluate)
    };
    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), DAEMON_TIMEOUT_MS);
    let res;
    try {
      res = await fetch(DAEMON_URL, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(body),
        signal: controller.signal
      });
    } finally {
      clearTimeout(timeoutId);
    }
    if (!res.ok) {
      throw new Error(`Daemon returned HTTP ${res.status}`);
    }
    const result = await res.json();
    if (result.verdict !== "PENDING") {
      decisionCache.set(payload.url, { result, timestamp: Date.now() });
    }
    return result;
  };
  const promise = exec().finally(() => {
    inFlightRequests.delete(payload.url);
  });
  if (!payload.force_evaluate) {
    inFlightRequests.set(payload.url, promise);
  }
  return promise;
}

// Seconds left on a time-limited site, from the daemon (2 s timeout); null on any failure.
async function timeLeft(domain) {
  const controller = new AbortController(), timeoutId = setTimeout(() => controller.abort(), 2000);
  try {
    const res = await fetch(`http://127.0.0.1:8765/api/time-left?domain=${encodeURIComponent(domain)}`, { cache: "no-store", signal: controller.signal });
    return res.ok ? await res.json() : null;
  } catch (err) { return null; } finally { clearTimeout(timeoutId); }
}
const toBlockPage = (tabId) => chrome.tabs.update(tabId, { url: chrome.runtime.getURL("ui/blocked.html") }).catch(() => {});

// Runtime message listener
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message.type === "LEKO_TIME_LEFT") { timeLeft(message.domain).then(sendResponse); return true; }
  if (message.type === "LEKO_TIME_UP") { if (sender.tab) toBlockPage(sender.tab.id); return false; }
  if (message.type === "EVALUATE_PAGE") {
    evaluateWithDaemon(message.payload)
      .then((res) => sendResponse(res))
      .catch((err) => {
        console.error("[Leko Blocker Background] Evaluation error (failing closed):", err);
        sendResponse({ verdict: "BLOCK", policy_triggered: "daemon_unavailable", error: String(err) });
      });
    return true; // Keep channel open for async response
  }

  if (message.type === "UPDATE_ADAPTERS") {
    registry.mergeRemoteManifest(message.url)
      .then((res) => sendResponse(res))
      .catch((err) => sendResponse({ success: false, error: String(err) }));
    return true;
  }
});

// Watch SPA history navigation on top-level frames (frameId === 0)
chrome.webNavigation.onHistoryStateUpdated.addListener((details) => {
  if (details.frameId !== 0) return;
  const normUrl = normalizeUrl(details.url);
  const lastNorm = lastNavigatedUrls.get(details.tabId);
  if (lastNorm === normUrl) return; // Deduplicate fragment/anchor updates
  lastNavigatedUrls.set(details.tabId, normUrl);
  chrome.tabs.sendMessage(details.tabId, {
    type: "SPA_NAVIGATION",
    url: details.url
  }).catch(() => {});
});

// Watch standard tab updates
chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  if (changeInfo.url && /^https?:\/\//i.test(changeInfo.url)) {
    const normUrl = normalizeUrl(changeInfo.url);
    if (lastNavigatedUrls.get(tabId) === normUrl) return;
    lastNavigatedUrls.set(tabId, normUrl);
    chrome.tabs.sendMessage(tabId, { type: "TAB_URL_CHANGED", url: changeInfo.url }).catch(() => {});
  }
});

// Clean up tab maps
chrome.tabs.onRemoved.addListener((tabId) => {
  lastNavigatedUrls.delete(tabId);
});

const POLICY_URL = "http://127.0.0.1:8765/api/policy";
const VERSION_URL = "http://127.0.0.1:8765/api/policy-version";
const EVENTS_URL = "http://127.0.0.1:8765/api/policy-events";
const HANDOFF_URL = "http://127.0.0.1:8765/api/block-handoff";
const EXCLUDED_DOMAINS = ["localhost", "127.0.0.1", "[::1]"];
let v2Policy = { version: "", allow_only: false, blocked: [], allowed: [] };
let lastHandoffAt = 0;

function hostOf(url) {
  try { return new URL(url).hostname.toLowerCase(); } catch (e) { return ""; }
}

function domainMatch(domain, entry) {
  const target = typeof entry === "string" ? entry : entry && entry.domain;
  return Boolean(target && target !== "*" && (domain === target || domain.endsWith("." + target)));
}

// A site is blocked when a rule names it, or allow-only is on and it is not an allowed site.
function siteBlocked(domain, policy) {
  if (!domain || EXCLUDED_DOMAINS.includes(domain)) return false;
  if ((policy.allowed || []).some((item) => domainMatch(domain, item))) return false;
  return Boolean(policy.allow_only) || (policy.blocked || []).some((item) => domainMatch(domain, item));
}

// A new rule only stops new page loads, so tabs already on a blocked site go to the block page.
async function moveBlockedTabs(policy) {
  for (const tab of await chrome.tabs.query({ url: ["http://*/*", "https://*/*"] })) {
    if (siteBlocked(hostOf(tab.url), policy)) toBlockPage(tab.id);
  }
}

// Chrome's redirect action takes `redirect.extensionPath`; any other shape fails the whole update.
const BLOCK_ACTION = { type: "redirect", redirect: { extensionPath: "/ui/blocked.html" } };

async function applyDnrRules(policy) {
  const rules = [];
  let id = 1;
  if (policy.allow_only) {
    rules.push({ id: id++, priority: 1, action: BLOCK_ACTION,
      condition: { urlFilter: "*", resourceTypes: ["main_frame"], excludedRequestDomains: EXCLUDED_DOMAINS } });
    const allowed = [...new Set((policy.allowed || []).map((item) => String(item)))];
    if (allowed.length) {
      rules.push({ id: id++, priority: 2, action: { type: "allow" },
        condition: { requestDomains: allowed, resourceTypes: ["main_frame"] } });
    }
  } else {
    for (const entry of (policy.blocked || [])) {
      if (!domainMatch("x." + entry.domain, entry)) continue;
      rules.push({ id: id++, priority: 1, action: BLOCK_ACTION, condition: {
        requestDomains: [entry.domain], resourceTypes: ["main_frame"], excludedRequestDomains: EXCLUDED_DOMAINS } });
    }
  }
  const current = await chrome.declarativeNetRequest.getDynamicRules();
  await chrome.declarativeNetRequest.updateDynamicRules({
    removeRuleIds: current.map((rule) => rule.id), addRules: rules
  });
}

async function syncPolicy(force) {
  try {
    const versionResponse = await fetch(VERSION_URL, { cache: "no-store" });
    if (!versionResponse.ok) return;
    const version = (await versionResponse.json()).version;
    if (!force && version === v2Policy.version) return;
    const response = await fetch(POLICY_URL, { cache: "no-store" });
    if (!response.ok) return;
    const next = await response.json();
    v2Policy = next;
    decisionCache.clear();
    await chrome.storage.local.set({ "leko-v2-policy": next });
    await applyDnrRules(next);
    await moveBlockedTabs(next);
  } catch (err) {
    console.warn("[Leko Blocker Background] policy sync failed", err);
  }
}

async function maybeHandoff(url) {
  const domain = hostOf(url);
  if (!siteBlocked(domain, v2Policy)) return;
  const entry = (v2Policy.blocked || []).find((item) => domainMatch(domain, item));
  const now = Date.now();
  if (now - lastHandoffAt < 3000) return;
  lastHandoffAt = now;
  try {
    await fetch(HANDOFF_URL, {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ domain, rule_id: entry ? entry.rule_id : "" })
    });
  } catch (err) {
    console.warn("[Leko Blocker Background] handoff failed", err);
  }
}

async function connectPolicyStream() {
  try {
    const response = await fetch(EVENTS_URL, { cache: "no-store" });
    if (!response.ok) return;
    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    while (true) {
      const result = await reader.read();
      if (result.done) break;
      if (decoder.decode(result.value).includes("event: version")) {
        await syncPolicy(true);
        break;
      }
    }
  } catch (err) {
    console.warn("[Leko Blocker Background] policy stream ended", err);
  }
  setTimeout(connectPolicyStream, 1000);
}

// Every worker start (browser start, install, reload, or turning the extension back on) restores
// the last policy, refreshes it, and listens for changes. onStartup alone misses all but the first.
chrome.storage.local.get("leko-v2-policy", (data) => {
  if (data && data["leko-v2-policy"] && !v2Policy.version) v2Policy = data["leko-v2-policy"];
  syncPolicy(true);
});
chrome.alarms.create("leko-v2-policy", { periodInMinutes: 0.5 });
connectPolicyStream();

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === "leko-v2-policy") syncPolicy(true);
});

chrome.webNavigation.onBeforeNavigate.addListener((details) => {
  if (details.frameId !== 0) return;
  maybeHandoff(details.url);
  syncPolicy(false);
});

chrome.tabs.onActivated.addListener(() => syncPolicy(false));
chrome.windows.onFocusChanged.addListener(() => syncPolicy(false));

// Native host heartbeat: tells the Leko enforcer this browser runs the extension.
const NATIVE_ALARM = "leko-native-host";
let nativePort = null, beatTimer = null, retryTimer = null, beatSeq = 0, reconnectMs = 1000;

function incognitoAllowed() {
  return new Promise((resolve) => {
    try { chrome.extension.isAllowedIncognitoAccess((ok) => resolve(Boolean(ok))); } catch (e) { resolve(false); }
  });
}

async function sendHeartbeat() {
  const port = nativePort, incognito = await incognitoAllowed();
  if (!port || port !== nativePort) return;
  beatSeq += 1;
  try {
    port.postMessage({ type: "heartbeat", seq: beatSeq, sent_at: Date.now(),
      extension_version: chrome.runtime.getManifest().version, incognito_allowed: incognito });
  } catch (err) { console.warn("[Leko Blocker Background] heartbeat failed", err); }
}

function scheduleReconnect() {
  if (retryTimer) return;
  retryTimer = setTimeout(() => { retryTimer = null; connectNativeHost(); }, reconnectMs);
  reconnectMs = Math.min(reconnectMs * 2, 30000);
}

function connectNativeHost() {
  if (nativePort) return;
  let port;
  try { port = chrome.runtime.connectNative("com.leko.enforcer"); } catch (e) { return scheduleReconnect(); }
  nativePort = port;
  port.onMessage.addListener((reply) => { if (reply && reply.ok === true) reconnectMs = 1000; });
  port.onDisconnect.addListener(() => {
    void chrome.runtime.lastError;
    if (nativePort !== port) return;
    clearInterval(beatTimer); nativePort = beatTimer = null; scheduleReconnect();
  });
  beatTimer = setInterval(sendHeartbeat, 5000);
  sendHeartbeat();
}

chrome.alarms.create(NATIVE_ALARM, { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name !== NATIVE_ALARM || nativePort) return;
  clearTimeout(retryTimer); retryTimer = null; connectNativeHost();
});
connectNativeHost();
