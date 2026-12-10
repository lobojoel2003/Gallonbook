<script lang="ts">
  import { app } from "../lib/app.svelte";
  import { KINDS } from "../lib/kinds";
  import Icon from "./Icon.svelte";
  import Sheet from "./Sheet.svelte";

  const groups = [...new Set(KINDS.map((k) => k.group))];
</script>

<Sheet title="Log a cellar entry" subtitle="Each entry posts to the gallon ledger the moment you save it." onclose={() => (app.logMenu = false)} wide>
  <div class="groups">
    {#each groups as g}
      <section>
        <div class="eyebrow">{g}</div>
        <div class="kinds">
          {#each KINDS.filter((k) => k.group === g) as k}
            <button class="kind" data-kind={k.kind} onclick={() => app.openEntry(k.kind)}>
              <span class="ic"><Icon name={k.icon} size={26} /></span>
              <span class="t">
                <strong>{k.label}</strong>
                <span>{k.desc}</span>
              </span>
            </button>
          {/each}
        </div>
      </section>
    {/each}
  </div>
</Sheet>

<style>
  .groups {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .kinds {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 10px;
    margin-top: 8px;
  }
  .kind {
    justify-content: flex-start;
    text-align: left;
    white-space: normal;
    min-height: 76px;
    padding: 12px 14px;
    gap: 14px;
    border-radius: 14px;
    background: var(--card);
  }
  .kind:hover {
    border-color: var(--wine);
    background: var(--wine-soft);
  }
  .ic {
    width: 46px;
    height: 46px;
    border-radius: 12px;
    background: var(--wine-soft);
    color: var(--wine);
    display: grid;
    place-items: center;
    flex: none;
  }
  .t {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .t span {
    font-weight: 400;
    color: var(--ink-2);
    font-size: 0.86rem;
  }
</style>
