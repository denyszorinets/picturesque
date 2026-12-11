import { describe, expect, it } from "vitest";
import { LoupeZoom, type ScrollBox } from "./loupe-zoom.svelte";

/** A 400 × 300 viewport over a 4000 × 3000 image. */
function box(left = 0, top = 0): ScrollBox {
  return {
    scrollLeft: left,
    scrollTop: top,
    clientWidth: 400,
    clientHeight: 300,
    scrollWidth: 4000,
    scrollHeight: 3000,
  };
}

function zoomedIn(): LoupeZoom {
  const zoom = new LoupeZoom();
  zoom.scroller = box();
  zoom.toggle();
  zoom.loaded(4000, 3000);
  return zoom;
}

describe("LoupeZoom", () => {
  it("toggles and starts fitted again on reset", () => {
    const zoom = new LoupeZoom();
    zoom.toggle();
    expect(zoom.zoomed).toBe(true);
    zoom.loaded(4000, 3000);
    expect(zoom.fullLoaded).toBe(true);

    zoom.reset();
    expect(zoom.zoomed).toBe(false);
    expect(zoom.fullLoaded).toBe(false);
  });

  it.each([
    ["the centre by default", undefined, 1800, 1350],
    ["the spot clicked", { x: 0.25, y: 0.75 }, 800, 2100],
  ])("centres on %s", (_name, point, left, top) => {
    const zoom = new LoupeZoom();
    zoom.scroller = box();
    zoom.toggle(point);
    zoom.loaded(4000, 3000);
    expect(zoom.scroller.scrollLeft).toBe(left);
    expect(zoom.scroller.scrollTop).toBe(top);
  });

  it("turns a click in the fitted image into a point", () => {
    const zoom = new LoupeZoom();
    zoom.scroller = box();
    const rect = { left: 100, top: 50, width: 400, height: 300 } as DOMRect;
    zoom.clickAt(rect, 200, 275);
    zoom.loaded(4000, 3000);
    expect(zoom.zoomed).toBe(true);
    // (0.25, 0.75) of the image.
    expect(zoom.scroller.scrollLeft).toBe(800);
    expect(zoom.scroller.scrollTop).toBe(2100);
  });

  it("keeps the spot in view when the image is replaced", () => {
    const zoom = zoomedIn();
    zoom.scroller!.scrollLeft = 600;
    zoom.scroller!.scrollTop = 450;
    zoom.keepSpot();

    zoom.scroller = box();
    zoom.loaded(4000, 3000);
    expect(zoom.scroller.scrollLeft).toBe(600);
    expect(zoom.scroller.scrollTop).toBe(450);
  });

  it("does not keep a spot before the full image has loaded", () => {
    const zoom = new LoupeZoom();
    zoom.scroller = box(600, 450);
    zoom.toggle();
    zoom.keepSpot();
    zoom.loaded(4000, 3000);
    expect(zoom.scroller.scrollLeft).toBe(1800);
  });

  it("pans by dragging and stays zoomed", () => {
    const zoom = zoomedIn();
    const start = { ...zoom.scroller! };
    expect(zoom.pointerDown(100, 100)).toBe(true);
    zoom.pointerMove(60, 130);
    zoom.pointerUp(60, 130);
    expect(zoom.scroller!.scrollLeft).toBe(start.scrollLeft + 40);
    expect(zoom.scroller!.scrollTop).toBe(start.scrollTop - 30);
    expect(zoom.zoomed).toBe(true);
  });

  it("zooms out on a click without dragging", () => {
    const zoom = zoomedIn();
    zoom.pointerDown(100, 100);
    zoom.pointerUp(102, 101);
    expect(zoom.zoomed).toBe(false);
  });

  it("does not pan without a scroller", () => {
    const zoom = new LoupeZoom();
    expect(zoom.pointerDown(0, 0)).toBe(false);
    zoom.pointerMove(10, 10);
    expect(zoom.scroller).toBeUndefined();
  });
});
