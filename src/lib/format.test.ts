import { describe, expect, it } from "vitest";
import { bottlesToGallons, date, gal, plural, relativeDays, units } from "./format";
import { parseRoute } from "./router.svelte";

describe("format", () => {
  it("formats gallons", () => {
    expect(gal(1234.4)).toBe("1,234");
    expect(gal(12.34)).toBe("12.3");
    expect(gal(-4)).toBe("−4.0");
    expect(gal(3, { sign: true })).toBe("+3.0");
    expect(gal(null)).toBe("–");
  });

  it("formats report units", () => {
    expect(units(0, "whole")).toBe("");
    expect(units(11300, "whole")).toBe("11,300");
    expect(units(12345, "tenths")).toBe("1,234.5");
  });

  it("converts bottles", () => {
    expect(bottlesToGallons(12, 750)).toBeCloseTo(2.378, 3);
  });

  it("formats dates without timezone drift", () => {
    expect(date("2026-01-01")).toBe("Jan 1, 2026");
    expect(date("2026-12-31", true)).toBe("Dec 31");
  });

  it("pluralizes and describes days", () => {
    expect(plural(1, "entry", "entries")).toBe("1 entry");
    expect(plural(1200, "bottle")).toBe("1,200 bottles");
    expect(relativeDays(0)).toBe("today");
    expect(relativeDays(-3)).toBe("3 days ago");
  });
});

describe("router", () => {
  it("parses hash routes", () => {
    expect(parseRoute("#/")).toEqual({ page: "cellar", params: [] });
    expect(parseRoute("#/report/2026-Q3")).toEqual({ page: "report", params: ["2026-Q3"] });
    expect(parseRoute("#/lots/abc")).toEqual({ page: "lots", params: ["abc"] });
    expect(parseRoute("")).toEqual({ page: "cellar", params: [] });
    expect(parseRoute("#/nope")).toEqual({ page: "cellar", params: [] });
  });
});
