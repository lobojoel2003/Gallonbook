<script lang="ts">
  import { call } from "../lib/api";
  import { app } from "../lib/app.svelte";
  import type { Frequency } from "../lib/types";
  import Icon from "../components/Icon.svelte";

  let { ondone }: { ondone: () => void } = $props();

  let name = $state("");
  let registry = $state("");
  let ein = $state("");
  let frequency = $state<Frequency>("annual");
  let busy = $state(false);

  async function create(e: Event) {
    e.preventDefault();
    busy = true;
    try {
      await call("winery.save", {
        name,
        registry_number: registry,
        ein,
        report_frequency: frequency,
      });
      app.toast({ kind: "ok", title: `Welcome, ${name}`, body: "Add your vessels and vineyard blocks in Setup, then start logging." });
      app.changed();
      ondone();
      location.hash = "#/setup/vessels";
    } catch (err) {
      app.error(err, "Could not create the book");
    } finally {
      busy = false;
    }
  }

  async function demo() {
    busy = true;
    try {
      const r = await call<{ year: number }>("demo.seed");
      app.toast({ kind: "ok", title: "Demo winery loaded", body: `Juniper Ridge Cellars, ${r.year - 1} and ${r.year} vintages. Everything is fictional.` });
      app.changed();
      ondone();
      location.hash = "#/";
    } catch (err) {
      app.error(err, "Could not load the demo");
    } finally {
      busy = false;
    }
  }
</script>

<div class="welcome">
  <div class="hero">
    <img src="/favicon.svg" alt="" width="84" height="84" />
    <h1>Gallonbook</h1>
    <p class="lead">A cellar log that writes the federal wine report. Log crush, press, rack, blend and bottle as they happen; Gallonbook keeps the gallon ledger by tax class and fills every line of TTB Form 5120.17.</p>
  </div>
  <div class="cards">
    <form class="card pad stack" onsubmit={create}>
      <h2>Start your winery's book</h2>
      <label class="field">Bonded winery name <input bind:value={name} required placeholder="Hillside Cellars" /></label>
      <div class="grid2">
        <label class="field">TTB registry number <input bind:value={registry} placeholder="BW-CA-12345" /></label>
        <label class="field">EIN <input bind:value={ein} placeholder="12-3456789" /></label>
      </div>
      <label class="field">
        How often you file
        <select bind:value={frequency}>
          <option value="annual">Annually (up to 20,000 gallons on hand)</option>
          <option value="quarterly">Quarterly (up to 60,000 gallons)</option>
          <option value="monthly">Monthly</option>
        </select>
      </label>
      <button class="primary" disabled={busy}><Icon name="check" /> Create book</button>
    </form>
    <div class="card pad stack demo">
      <h2>Look around first</h2>
      <p class="muted">Load a fictional winery with two vintages of cellar work: crush through bottling, a Cabernet blend, a fortified Zinfandel, taxpaid sales and a filed report.</p>
      <button disabled={busy} onclick={demo} data-testid="load-demo"><Icon name="cellar" /> Load the demo winery</button>
      <p class="tiny faint">You can start a real book later in a new file.</p>
    </div>
  </div>
</div>

<style>
  .welcome {
    max-width: 980px;
    margin: 6vh auto;
    padding: 0 20px;
  }
  .hero {
    text-align: center;
    margin-bottom: 30px;
  }
  .hero h1 {
    font-size: 2.6rem;
    margin-top: 10px;
  }
  .lead {
    font-size: 1.15rem;
    color: var(--ink-2);
    max-width: 640px;
    margin: 10px auto 0;
  }
  .cards {
    display: grid;
    grid-template-columns: 1.4fr 1fr;
    gap: 18px;
  }
  @media (max-width: 800px) {
    .cards {
      grid-template-columns: 1fr;
    }
  }
  .demo {
    background: var(--gold-soft);
  }
</style>
