<script lang="ts">
  // Simple stroke icons drawn for Gallonbook (24×24, currentColor).
  let { name, size = 22 }: { name: string; size?: number } = $props();

  const paths: Record<string, string> = {
    cellar: "M5 20V9.5C5 7 8 5.5 12 5.5S19 7 19 9.5V20M5 20h14M8 20v2M16 20v2M5 13h14M9 9.5h2",
    log: "M7 3h10a2 2 0 0 1 2 2v15l-3-2-2 2-2-2-2 2-2-2-3 2V5a2 2 0 0 1 2-2zM9 8h6M9 12h6M9 16h3",
    lots: "M12 3l8 4.5v9L12 21l-8-4.5v-9L12 3zM12 12l8-4.5M12 12L4 7.5M12 12v9",
    ledger: "M4 19V5M4 19h16M8 15l3-4 3 2 5-6",
    report: "M7 3h7l5 5v13H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM14 3v5h5M9 13h6M9 17h6M9 9h2",
    setup: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z",
    plus: "M12 5v14M5 12h14",
    sync: "M20 11a8 8 0 0 0-14.8-3.7M4 4v4h4M4 13a8 8 0 0 0 14.8 3.7M20 20v-4h-4",
    check: "M5 12.5l4.5 4.5L19 7",
    alert: "M12 3l9.5 17H2.5L12 3zM12 10v4M12 17.5v.5",
    info: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v6M12 7.5v.5",
    close: "M6 6l12 12M18 6L6 18",
    chevron: "M9 6l6 6-6 6",
    back: "M15 6l-6 6 6 6",
    download: "M12 4v11M7 10l5 5 5-5M5 20h14",
    grape: "M12 7a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM8 11.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM16 11.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM12 16a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM12 21a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5z",
    press: "M5 4h14M7 4v4h10V4M9 8v3M15 8v3M6 11h12l-1 9H7l-1-9z",
    rack: "M4 6h7v9H4zM13 11h7v9h-7zM11 9h4a2 2 0 0 1 2 2",
    ferment: "M9 3h6M10 3v5l-5 9a2.5 2.5 0 0 0 2.2 4h9.6a2.5 2.5 0 0 0 2.2-4l-5-9V3M8 14h8M11 17h.5M14 16h.5",
    blend: "M6 3v5a6 6 0 0 0 12 0V3M12 14v7M8 21h8",
    treatment: "M14 4l6 6M5 19l9-9M11 7l6 6M4 20l3-1-2-2-1 3z",
    bottle: "M10 2h4v4l1.5 2.5V20a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2V8.5L10 6V2zM8.5 13h7",
    removal: "M3 7h11v9H3zM14 10h4l3 3v3h-7M6.5 19a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM17.5 19a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z",
    receipt: "M21 7H10v9h11zM10 10H6l-3 3v3h7M17.5 19a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM6.5 19a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3z",
    dump: "M9 2h4v3l1 2v6M5 14h14l-2 7H7l-2-7zM12 11v6M9.5 14.5L12 17l2.5-2.5",
    gauge: "M6 3v18M6 6h3M6 10h5M6 14h3M6 18h5M14 21V9l3-3 3 3v12",
    count: "M4 4h16v16H4zM9 4v16M15 4v16M4 12h16",
    write: "M4 20h4L19 9l-4-4L4 16v4zM13.5 6.5l4 4",
    lock: "M6 11h12v10H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
    search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4",
    calendar: "M4 6h16v15H4zM4 10h16M8 3v5M16 3v5",
    tank: "M6 20V8c0-2.5 2.7-4 6-4s6 1.5 6 4v12M6 20h12M9 20v2M15 20v2",
    barrel: "M6 4h12c1.5 3 1.5 13 0 16H6c-1.5-3-1.5-13 0-16zM5 9h14M5 15h14",
    filed: "M7 3h7l5 5v13H7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM9 14l2 2 4-4",
    void: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM5.6 5.6l12.8 12.8",
  };
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 24 24"
  fill="none"
  stroke="currentColor"
  stroke-width="1.8"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
  style="flex: none"
>
  <path d={paths[name] ?? paths.info} />
</svg>
