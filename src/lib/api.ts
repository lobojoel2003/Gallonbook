// Transport-agnostic API client. Inside the Tauri desktop shell calls go over
// IPC; in a browser (served by `gallonbook serve`) they go over HTTP.

export class ApiError extends Error {
  code: string;
  constructor(message: string, code = "error") {
    super(message);
    this.code = code;
  }
}

const TOKEN_KEY = "gallonbook.token";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Pick up `#token=...` from the URL once, then keep it in local storage. */
export function captureToken(): void {
  if (typeof window === "undefined") return;
  const m = window.location.hash.match(/token=([^&]+)/);
  if (m) {
    localStorage.setItem(TOKEN_KEY, decodeURIComponent(m[1]));
    window.location.hash = "#/";
  }
}

export function token(): string | null {
  try {
    return localStorage.getItem(TOKEN_KEY);
  } catch {
    return null;
  }
}

export async function call<T = unknown>(method: string, params?: unknown): Promise<T> {
  if (isTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    try {
      return await invoke<T>("api_call", { method, params: params ?? null });
    } catch (e) {
      const err = e as { error?: string; code?: string } | string;
      if (typeof err === "string") throw new ApiError(err);
      throw new ApiError(err.error ?? "Unknown error", err.code);
    }
  }
  const headers: Record<string, string> = { "content-type": "application/json" };
  const t = token();
  if (t) headers.authorization = `Bearer ${t}`;
  let resp: Response;
  try {
    resp = await fetch(`/api/call/${method}`, {
      method: "POST",
      headers,
      body: JSON.stringify(params ?? null),
    });
  } catch {
    throw new ApiError("Cannot reach the Gallonbook server", "offline");
  }
  const body = await resp.json().catch(() => ({ error: resp.statusText }));
  if (!resp.ok) throw new ApiError(body.error ?? resp.statusText, body.code ?? String(resp.status));
  return body as T;
}

/** Save or download the PDF worksheet for a period. Returns a short message. */
export async function exportPdf(period: string, suggestedName: string): Promise<string> {
  if (isTauri()) {
    const { save } = await import("@tauri-apps/plugin-dialog");
    const path = await save({
      defaultPath: suggestedName,
      filters: [{ name: "PDF", extensions: ["pdf"] }],
    });
    if (!path) return "";
    await call("report.pdf_save", { period, path });
    try {
      const { openPath } = await import("@tauri-apps/plugin-opener");
      await openPath(path);
    } catch {
      // Opening is a convenience; the file is saved either way.
    }
    return `Saved ${path}`;
  }
  const headers: Record<string, string> = {};
  const t = token();
  if (t) headers.authorization = `Bearer ${t}`;
  const resp = await fetch(`/api/report.pdf?period=${encodeURIComponent(period)}`, { headers });
  if (!resp.ok) throw new ApiError("Could not create the PDF");
  const blob = await resp.blob();
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = suggestedName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 5000);
  return `Downloaded ${suggestedName}`;
}
