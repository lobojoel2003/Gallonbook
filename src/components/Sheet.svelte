<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    title,
    subtitle = "",
    onclose,
    variant = "dialog",
    wide = false,
    children,
    footer,
  }: {
    title: string;
    subtitle?: string;
    onclose: () => void;
    variant?: "dialog" | "drawer";
    wide?: boolean;
    children: Snippet;
    footer?: Snippet;
  } = $props();

  function onkey(e: KeyboardEvent) {
    if (e.key === "Escape") onclose();
  }
</script>

<svelte:window onkeydown={onkey} />

<div class="backdrop" role="presentation" onclick={onclose}></div>
<div class="sheet {variant}" class:wide role="dialog" aria-modal="true" aria-label={title}>
  <header>
    <div>
      <h2>{title}</h2>
      {#if subtitle}<div class="muted small">{subtitle}</div>{/if}
    </div>
    <button class="ghost close" onclick={onclose} aria-label="Close"><Icon name="close" /></button>
  </header>
  <div class="body">
    {@render children()}
  </div>
  {#if footer}
    <footer>{@render footer()}</footer>
  {/if}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(30, 20, 18, 0.38);
    z-index: 40;
    animation: fade 0.15s ease-out;
  }
  .sheet {
    position: fixed;
    z-index: 41;
    background: var(--paper);
    display: flex;
    flex-direction: column;
    box-shadow: var(--shadow-lg);
  }
  .dialog {
    left: 50%;
    top: 4vh;
    transform: translateX(-50%);
    width: min(720px, 96vw);
    max-height: 92vh;
    border-radius: 18px;
    animation: rise 0.18s ease-out;
  }
  .dialog.wide {
    width: min(980px, 96vw);
  }
  .drawer {
    right: 0;
    top: 0;
    bottom: 0;
    width: min(560px, 100vw);
    border-radius: 18px 0 0 18px;
    animation: slide 0.18s ease-out;
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
    padding: 20px 22px 14px;
    border-bottom: 1px solid var(--rule);
  }
  .close {
    margin: -8px -10px 0 0;
    padding: 0 12px;
  }
  .body {
    padding: 18px 22px 22px;
    overflow: auto;
    flex: 1;
  }
  footer {
    padding: 14px 22px;
    border-top: 1px solid var(--rule);
    display: flex;
    gap: 12px;
    justify-content: flex-end;
    align-items: center;
    background: var(--card);
    border-radius: 0 0 18px 18px;
  }
  .drawer footer {
    border-radius: 0 0 0 18px;
  }
  @media (max-width: 640px) {
    .dialog {
      top: auto;
      bottom: 0;
      max-height: 94vh;
      width: 100vw;
      border-radius: 18px 18px 0 0;
    }
    .drawer {
      width: 100vw;
      border-radius: 0;
    }
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translate(-50%, 12px);
    }
  }
  @keyframes slide {
    from {
      transform: translateX(30px);
      opacity: 0;
    }
  }
</style>
