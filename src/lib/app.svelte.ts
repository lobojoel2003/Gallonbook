// App-wide state: a data version that pages watch to reload after changes,
// toasts, and the entry sheet.

import { call } from "./api";
import type { SyncStatus } from "./types";

export interface Toast {
  id: number;
  kind: "ok" | "warn" | "error";
  title: string;
  body?: string;
  lines?: string[];
  action?: { label: string; href: string };
}

class AppState {
  /** Bumped after every write; pages reload when it changes. */
  version = $state(0);
  toasts = $state<Toast[]>([]);
  /** Entry kind being logged, or null. */
  sheet = $state<{ kind: string; preset?: Record<string, unknown> } | null>(null);
  logMenu = $state(false);
  sync = $state<SyncStatus | null>(null);
  syncing = $state(false);
  private nextId = 1;

  changed() {
    this.version += 1;
    void this.refreshSync();
  }

  toast(t: Omit<Toast, "id">, ms = 6000) {
    const id = this.nextId++;
    this.toasts = [...this.toasts, { ...t, id }];
    if (ms > 0) setTimeout(() => this.dismiss(id), ms);
  }

  dismiss(id: number) {
    this.toasts = this.toasts.filter((t) => t.id !== id);
  }

  error(e: unknown, title = "Something went wrong") {
    this.toast({ kind: "error", title, body: e instanceof Error ? e.message : String(e) }, 9000);
  }

  openEntry(kind: string, preset?: Record<string, unknown>) {
    this.logMenu = false;
    this.sheet = { kind, preset };
  }

  async refreshSync() {
    try {
      this.sync = await call<SyncStatus>("sync.status");
    } catch {
      this.sync = null;
    }
  }

  async runSync(quiet = false) {
    if (this.syncing) return;
    this.syncing = true;
    try {
      const r = await call<{ pushed: number; pulled: number }>("sync.run");
      if (!quiet || r.pulled > 0) {
        this.toast({
          kind: "ok",
          title: "Synced",
          body: `Sent ${r.pushed} change${r.pushed === 1 ? "" : "s"}, received ${r.pulled}.`,
        });
      }
      if (r.pulled > 0) this.version += 1;
    } catch (e) {
      if (!quiet) this.error(e, "Sync failed");
    } finally {
      this.syncing = false;
      await this.refreshSync();
    }
  }
}

export const app = new AppState();
