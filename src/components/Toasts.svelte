<script lang="ts">
  import { app } from "../lib/app.svelte";
  import Icon from "./Icon.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}" role="status">
      <span class="ic"><Icon name={t.kind === "ok" ? "check" : "alert"} /></span>
      <div class="txt">
        <strong>{t.title}</strong>
        {#if t.body}<div>{t.body}</div>{/if}
        {#if t.lines}
          {#each t.lines as l}<div class="line">{l}</div>{/each}
        {/if}
        {#if t.action}<a href={t.action.href} onclick={() => app.dismiss(t.id)}>{t.action.label}</a>{/if}
      </div>
      <button class="ghost small" aria-label="Dismiss" onclick={() => app.dismiss(t.id)}><Icon name="close" size={18} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 18px;
    bottom: 18px;
    z-index: 60;
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: min(440px, calc(100vw - 36px));
  }
  .toast {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    background: var(--card);
    border: 1px solid var(--rule);
    border-left: 5px solid var(--ok);
    border-radius: 12px;
    box-shadow: var(--shadow-lg);
    padding: 12px 8px 12px 14px;
    animation: pop 0.18s ease-out;
  }
  .toast.warn {
    border-left-color: var(--warn);
  }
  .toast.error {
    border-left-color: var(--err);
  }
  .ic {
    color: var(--ok);
    margin-top: 1px;
  }
  .warn .ic {
    color: var(--warn);
  }
  .error .ic {
    color: var(--err);
  }
  .txt {
    flex: 1;
    font-size: 0.92rem;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .line {
    color: var(--warn);
    font-size: 0.86rem;
  }
  .txt a {
    font-weight: 600;
    margin-top: 2px;
  }
  @media (max-width: 760px) {
    .toasts {
      bottom: 86px;
    }
  }
  @keyframes pop {
    from {
      transform: translateY(8px);
      opacity: 0;
    }
  }
</style>
