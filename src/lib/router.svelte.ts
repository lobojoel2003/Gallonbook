// Minimal hash router: works the same in Tauri and behind `gallonbook serve`.

export type Page = "cellar" | "log" | "lots" | "ledger" | "report" | "setup";

const PAGES: Page[] = ["cellar", "log", "lots", "ledger", "report", "setup"];

export interface Route {
  page: Page;
  params: string[];
}

export function parseRoute(hash: string): Route {
  const parts = hash.replace(/^#\/?/, "").split("/").filter(Boolean).map(decodeURIComponent);
  const page = (parts[0] ?? "cellar") as Page;
  if (!PAGES.includes(page)) return { page: "cellar", params: [] };
  return { page, params: parts.slice(1) };
}

class Router {
  route = $state<Route>(parseRoute(typeof window === "undefined" ? "" : window.location.hash));

  constructor() {
    if (typeof window !== "undefined") {
      window.addEventListener("hashchange", () => {
        this.route = parseRoute(window.location.hash);
      });
    }
  }

  go(page: Page, ...params: string[]) {
    const hash = `#/${[page, ...params].map(encodeURIComponent).join("/")}`;
    if (window.location.hash !== hash) window.location.hash = hash;
  }
}

export const router = new Router();

export function href(page: Page, ...params: string[]): string {
  return `#/${[page, ...params].map(encodeURIComponent).join("/")}`;
}
