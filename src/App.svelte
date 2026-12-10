<script lang="ts">
  import { onMount } from "svelte";
  import { call } from "./lib/api";
  import { app } from "./lib/app.svelte";
  import { href, router, type Page } from "./lib/router.svelte";
  import type { Winery } from "./lib/types";
  import EntryForm from "./components/EntryForm.svelte";
  import Icon from "./components/Icon.svelte";
  import LogMenu from "./components/LogMenu.svelte";
  import Toasts from "./components/Toasts.svelte";
  import Cellar from "./pages/Cellar.svelte";
  import Journal from "./pages/Journal.svelte";
  import Ledger from "./pages/Ledger.svelte";
  import Lots from "./pages/Lots.svelte";
  import Report from "./pages/Report.svelte";
  import Setup from "./pages/Setup.svelte";
  import Welcome from "./pages/Welcome.svelte";

  let phase = $state<"loading" | "welcome" | "ready" | "error">("loading");
  let winery = $state<Winery | null>(null);
  let failure = $state("");

  const NAV: { page: Page; label: string; icon: string }[] = [
    { page: "cellar", label: "Cellar", icon: "cellar" },
    { page: "log", label: "Log", icon: "log" },
    { page: "lots", label: "Lots", icon: "lots" },
    { page: "ledger", label: "Ledger", icon: "ledger" },
    { page: "report", label: "Report", icon: "report" },
    { page: "setup", label: "Setup", icon: "setup" },
  ];

  async function boot() {
    try {
      const r = await call<{ winery: Winery; initialized: boolean }>("winery.get");
      winery = r.winery;
      phase = r.initialized ? "ready" : "welcome";
      await app.refreshSync();
      if (app.sync?.configured) void app.runSync(true);
    } catch (e) {
      failure = e instanceof Error ? e.message : String(e);
      phase = "error";
    }
  }

  onMount(() => {
    void boot();
    // Background sync every five minutes when configured.
    const t = setInterval(() => {
      if (app.sync?.configured && document.visibilityState === "visible") void app.runSync(true);
    }, 5 * 60 * 1000);
    return () => clearInterval(t);
  });

  $effect(() => {
    void app.version;
    if (phase === "ready") {
      call<{ winery: Winery }>("winery.get")
        .then((r) => (winery = r.winery))
        .catch(() => {});
    }
  });

  const route = $derived(router.route);

  // Navigating anywhere closes open entry sheets and the log menu.
  $effect(() => {
    void router.route;
    app.sheet = null;
    app.logMenu = false;
  });
  const syncTone = $derived(
    !app.sync?.configured ? "off" : app.sync.last_error ? "err" : app.sync.pending > 0 ? "pending" : "ok",
  );
</script>

{#if phase === "loading"}
  <div class="boot"><img src="/favicon.svg" alt="" width="64" height="64" /></div>
{:else if phase === "error"}
  <div class="boot">
    <div class="card pad stack" style="max-width: 520px">
      <h2>Gallonbook can't open the book</h2>
      <p class="muted">{failure}</p>
      <button onclick={() => location.reload()}>Try again</button>
    </div>
  </div>
{:else if phase === "welcome"}
  <Welcome ondone={() => (phase = "ready")} />
{:else}
  <div class="shell">
    <nav class="rail" aria-label="Main">
      <a class="brand" href={href("cellar")} aria-label="Gallonbook home"><img src="/favicon.svg" alt="" width="40" height="40" /></a>
      {#each NAV as n}
        <a class="nav" class:on={route.page === n.page} href={href(n.page)} aria-current={route.page === n.page ? "page" : undefined}>
          <Icon name={n.icon} size={24} />
          <span>{n.label}</span>
        </a>
      {/each}
    </nav>
    <div class="main">
      <header class="top">
        <div class="who">
          <strong>{winery?.name}</strong>
          {#if winery?.registry_number}<span class="faint small">{winery.registry_number}</span>{/if}
        </div>
        <span class="spacer"></span>
        {#if app.sync?.configured}
          <button class="ghost small sync {syncTone}" onclick={() => app.runSync()} disabled={app.syncing} title={app.sync.last_error ?? `Last sync ${app.sync.last_sync ?? "never"}`}>
            <span class:spin={app.syncing}><Icon name="sync" size={18} /></span>
            <span class="hide-sm">{app.syncing ? "Syncing" : syncTone === "err" ? "Sync error" : app.sync.pending ? `${app.sync.pending} to sync` : "Synced"}</span>
          </button>
        {/if}
        <button class="primary log-btn" onclick={() => (app.logMenu = true)} data-testid="log-entry">
          <Icon name="plus" /> Log entry
        </button>
      </header>
      <main>
        {#if route.page === "cellar"}
          <Cellar />
        {:else if route.page === "log"}
          <Journal id={route.params[0] ?? ""} />
        {:else if route.page === "lots"}
          <Lots id={route.params[0] ?? ""} />
        {:else if route.page === "ledger"}
          <Ledger />
        {:else if route.page === "report"}
          <Report period={route.params[0] ?? ""} />
        {:else if route.page === "setup"}
          <Setup tab={route.params[0] ?? "winery"} />
        {/if}
      </main>
    </div>
  </div>
  {#if app.logMenu}<LogMenu />{/if}
  {#if app.sheet}
    {#key app.sheet}
      <EntryForm kind={app.sheet.kind} preset={app.sheet.preset} />
    {/key}
  {/if}
{/if}
<Toasts />

<style>
  .boot {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 20px;
  }
  .shell {
    display: flex;
    min-height: 100vh;
  }
  .rail {
    position: fixed;
    inset: 0 auto 0 0;
    width: var(--rail);
    background: var(--card);
    border-right: 1px solid var(--rule);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 14px 8px;
    z-index: 20;
  }
  .brand {
    margin-bottom: 14px;
  }
  .nav {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 10px 4px;
    border-radius: 12px;
    color: var(--ink-2);
    font-size: 0.76rem;
    font-weight: 650;
  }
  .nav:hover {
    background: var(--paper-2);
    text-decoration: none;
  }
  .nav.on {
    background: var(--wine-soft);
    color: var(--wine);
  }
  .main {
    flex: 1;
    margin-left: var(--rail);
    min-width: 0;
  }
  .top {
    position: sticky;
    top: 0;
    z-index: 15;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 28px;
    background: color-mix(in srgb, var(--paper) 88%, transparent);
    backdrop-filter: blur(10px);
    border-bottom: 1px solid var(--rule);
  }
  .who {
    display: flex;
    flex-direction: column;
    line-height: 1.2;
  }
  .log-btn {
    min-height: 50px;
    padding: 0 22px;
    font-size: 1.02rem;
    border-radius: 12px;
  }
  .sync.ok {
    color: var(--ok);
  }
  .sync.err {
    color: var(--err);
  }
  .sync.pending {
    color: var(--warn);
  }
  .spin {
    display: inline-flex;
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  main {
    padding: 26px 28px 80px;
    max-width: 1480px;
  }
  @media (max-width: 760px) {
    .rail {
      inset: auto 0 0 0;
      width: 100%;
      height: 68px;
      flex-direction: row;
      border-right: none;
      border-top: 1px solid var(--rule);
      padding: 6px;
      justify-content: space-around;
      padding-bottom: max(6px, env(safe-area-inset-bottom));
    }
    .brand {
      display: none;
    }
    .nav {
      padding: 6px 2px;
    }
    .main {
      margin-left: 0;
    }
    .top {
      padding: 10px 16px;
    }
    main {
      padding: 18px 16px 100px;
    }
    .hide-sm {
      display: none;
    }
    .who {
      display: none;
    }
  }
</style>
