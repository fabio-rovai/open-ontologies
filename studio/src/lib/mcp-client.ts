import { invoke } from '@tauri-apps/api/core';

// All MCP calls go through the Tauri backend (Rust → localhost, configurable port)
// This avoids webview fetch restrictions and handles SSE parsing in Rust

// Rust (engine::engine_port) is the single source of truth for the port:
// asked for once via a Tauri command and cached, rather than duplicated in
// a frontend env var that could disagree with what the engine actually
// bound to.
let cachedPort: string | null = null;

async function enginePort(): Promise<string> {
  if (cachedPort === null) {
    cachedPort = String(await invoke<number>('get_engine_port'));
  }
  return cachedPort;
}

async function mcpCall(method: string, params: Record<string, unknown> = {}): Promise<unknown> {
  try {
    return await invoke('mcp_call', { method, params });
  } catch (e) {
    // A restarted engine invalidates the stored session and every call then
    // fails with "Session not found" until something re-initialises. A panel
    // that calls before any session exists gets "Session ID is required".
    // Either way, initialise here once and retry.
    const msg = e instanceof Error ? e.message : String(e);
    if (method !== 'initialize' && /session not found|not found|session id is required/i.test(msg)) {
      await invoke('mcp_call', {
        method: 'initialize',
        params: {
          protocolVersion: '2025-03-26', capabilities: {},
          clientInfo: { name: 'open-ontologies-studio', version: '1.0.0' },
        },
      });
      try { await invoke('mcp_call', { method: 'notifications/initialized', params: {} }); } catch { /* ok */ }
      return invoke('mcp_call', { method, params });
    }
    throw e;
  }
}

// Sessionless REST API: direct access to shared graph store, no MCP session required
async function apiBase(): Promise<string> {
  return `http://127.0.0.1:${await enginePort()}/api`;
}

async function apiGet(path: string): Promise<unknown> {
  const resp = await fetch(`${await apiBase()}${path}`);
  return resp.json();
}

async function apiPost(path: string, body: Record<string, unknown>): Promise<unknown> {
  const resp = await fetch(`${await apiBase()}${path}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(body),
  });
  return resp.json();
}

// --- Public API ---

export async function initialize(): Promise<boolean> {
  try {
    await mcpCall('initialize', {
      protocolVersion: '2025-03-26',
      capabilities: {},
      clientInfo: { name: 'open-ontologies-studio', version: '1.0.0' },
    });
    // notifications/initialized is a one-way notification, ignore errors
    try { await mcpCall('notifications/initialized', {}); } catch { /* ok */ }
    return true;
  } catch (e) {
    console.error('MCP init failed:', e);
    return false;
  }
}

export async function callTool(name: string, args: Record<string, unknown> = {}): Promise<string> {
  const result = await mcpCall('tools/call', { name, arguments: args }) as {
    content?: Array<{ type: string; text?: string }>;
  };
  if (result?.content) {
    return result.content
      .filter((c: { type: string }) => c.type === 'text')
      .map((c: { text?: string }) => c.text || '')
      .join('\n');
  }
  return JSON.stringify(result);
}

export async function listTools(): Promise<Array<{ name: string; description: string; inputSchema: unknown }>> {
  const result = await mcpCall('tools/list', {}) as {
    tools?: Array<{ name: string; description: string; inputSchema: unknown }>;
  };
  return result?.tools || [];
}

export async function getStats(): Promise<{ triples: number; classes: number; properties: number; individuals: number }> {
  try {
    const result = await apiGet('/stats') as Record<string, number>;
    return {
      triples: result.triples ?? 0,
      classes: result.classes ?? 0,
      properties: result.properties ?? 0,
      individuals: result.individuals ?? 0,
    };
  } catch {
    return { triples: 0, classes: 0, properties: 0, individuals: 0 };
  }
}

export async function loadTurtle(turtle: string): Promise<string> {
  const result = await apiPost('/load-turtle', { turtle }) as Record<string, unknown>;
  if (result.error) throw new Error(String(result.error));
  return JSON.stringify(result);
}

export async function sparqlQuery(query: string): Promise<string> {
  const result = await apiPost('/query', { query });
  return JSON.stringify(result);
}

export async function sparqlUpdate(query: string): Promise<void> {
  await apiPost('/update', { query });
}

export async function validate(turtle: string): Promise<string> {
  return callTool('onto_validate', { input: turtle, inline: true });
}

export async function lint(turtle: string): Promise<string> {
  return callTool('onto_lint', { input: turtle, inline: true });
}

const LIVE_FILE = '~/.open-ontologies/studio-live.ttl';

// The file the toolbar names: every automatic save writes it and a reconnect
// reloads it. It starts as LIVE_FILE and moves only when a Save As succeeds,
// so the toolbar and the auto-save cannot name different files (#423).
let projectFile = LIVE_FILE;

export function currentProjectFile(): string {
  return projectFile;
}

export async function saveGraphToFile(): Promise<boolean> {
  try {
    const result = await apiPost('/save', { path: projectFile, format: 'turtle' }) as Record<string, unknown>;
    if (result.error) {
      console.warn('Failed to save graph to file:', result.error);
      return false;
    }
    return true;
  } catch (e) {
    console.warn('Failed to save graph to file:', e);
    return false;
  }
}

export async function saveGraphAs(path: string): Promise<void> {
  const result = await apiPost('/save', { path, format: 'turtle' }) as Record<string, unknown>;
  if (result.error) throw new Error(String(result.error));
  projectFile = path;
}

export async function loadGraphFromFile(): Promise<boolean> {
  try {
    const result = await apiPost('/load', { path: projectFile }) as Record<string, unknown>;
    return result.ok === true && ((result.triples_loaded as number) ?? 0) > 0;
  } catch {
    return false;
  }
}

export interface LineageEvent {
  session: string;
  seq: number;
  ts: string;
  type: string;
  op: string;
  details: string;
}

export async function getLineage(): Promise<LineageEvent[]> {
  try {
    const result = await apiGet('/lineage') as { events: LineageEvent[] };
    return result.events ?? [];
  } catch { return []; }
}

export async function enforce(rulePack: string): Promise<string> {
  return callTool('onto_enforce', { rule_pack: rulePack });
}

/**
 * `onto_version` and `onto_rollback` both take `label`. A rejected call comes
 * back as text and not as an exception, so the answer is read here: a caller
 * that thinks a refused snapshot was saved offers an Undo that does nothing.
 */
async function callVersionTool(name: 'onto_version' | 'onto_rollback', label: string): Promise<void> {
  const text = await callTool(name, { label });
  let ok = false;
  try { ok = (JSON.parse(text) as { ok?: unknown }).ok === true; } catch { /* not JSON, so not a success */ }
  if (!ok) throw new Error(`${name} failed: ${text}`);
}

export async function saveVersion(label: string): Promise<void> {
  await callVersionTool('onto_version', label);
}

export async function rollbackToVersion(label: string): Promise<void> {
  await callVersionTool('onto_rollback', label);
}

export async function clearStore(): Promise<string> {
  return callTool('onto_clear');
}
