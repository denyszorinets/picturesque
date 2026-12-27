import { describe, expect, it } from "vitest";
import { logLine } from "./log";
import { i18n } from "../i18n";

describe("logLine", () => {
  it("translates saved import messages without rewriting paths or unknown errors", () => {
    i18n.choose("zh-Hans");
    try {
      const folder = "C:\\相机卡\\New photos";
      expect(logLine("Found 4 new photos in " + folder).detail.join("")).toBe(
        "在 " + folder + " 中发现 4 张新照片",
      );
      const message = "A.JPG: imported to 2026/A.JPG";
      expect(logLine(message)).toEqual({
        subject: "A.JPG",
        detail: ["已导入到 2026/", "A.JPG"],
      });
      expect(logLine("A.JPG: failed: disk full").detail).toEqual([
        "failed: disk full",
      ]);
    } finally {
      i18n.choose(null);
    }
  });

  it("splits the file from what happened, and paths after each slash", () => {
    expect(
      logLine("IMG_0042.JPG: imported to 2026/2026-10-12/IMG_0042.JPG"),
    ).toEqual({
      subject: "IMG_0042.JPG",
      detail: ["imported to 2026/", "2026-10-12/", "IMG_0042.JPG"],
    });
  });

  it("keeps a message without a subject whole", () => {
    expect(logLine("Scan finished")).toEqual({
      subject: null,
      detail: ["Scan finished"],
    });
  });

  it("splits at the first colon only", () => {
    expect(logLine("a.jpg: failed: disk full")).toEqual({
      subject: "a.jpg",
      detail: ["failed: disk full"],
    });
  });
});
