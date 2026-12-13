/** A point in the photo, from 0 to 1 on each axis. */
export interface Point {
  x: number;
  y: number;
}

/** The scrolling part of an element (an HTMLElement in the app). */
export interface ScrollBox {
  scrollLeft: number;
  scrollTop: number;
  readonly clientWidth: number;
  readonly clientHeight: number;
  readonly scrollWidth: number;
  readonly scrollHeight: number;
}

/** A pointer that moves less than this many pixels is a click, not a drag. */
const CLICK_SLOP = 4;

const CENTRE: Point = { x: 0.5, y: 0.5 };

/**
 * Zoom and pan in the loupe: fitted or at 100%, centred on the spot that
 * was clicked, panned by dragging, and kept on the same spot when the
 * other file of a pair is shown.
 */
export class LoupeZoom {
  zoomed = $state(false);
  /** The full-size image has loaded (it replaces the preview when zoomed). */
  fullLoaded = $state(false);
  /** The element that scrolls the full-size image. */
  scroller = $state.raw<ScrollBox | undefined>();
  /** Where to centre when the full-size image loads. */
  private focus: Point = CENTRE;
  private drag: { x: number; y: number; left: number; top: number } | null =
    null;

  /** A new photo starts fitted. */
  reset(): void {
    this.zoomed = false;
    this.fullLoaded = false;
  }

  /** Zooms in on `point` (the centre by default), or back out. */
  toggle(point: Point = CENTRE): void {
    this.focus = point;
    this.zoomed = !this.zoomed;
  }

  /** Zooms in on the spot clicked in the fitted image. */
  clickAt(rect: DOMRect, clientX: number, clientY: number): void {
    this.toggle({
      x: (clientX - rect.left) / rect.width,
      y: (clientY - rect.top) / rect.height,
    });
  }

  /** Remembers the spot in view, before the image is replaced. */
  keepSpot(): void {
    const box = this.scroller;
    if (!this.zoomed || !this.fullLoaded || !box || box.scrollWidth <= 0)
      return;
    this.focus = {
      x: (box.scrollLeft + box.clientWidth / 2) / box.scrollWidth,
      y: (box.scrollTop + box.clientHeight / 2) / box.scrollHeight,
    };
  }

  /** The full-size image of `width` × `height` pixels has loaded. */
  loaded(width: number, height: number): void {
    this.fullLoaded = true;
    const box = this.scroller;
    if (!box) return;
    box.scrollLeft = width * this.focus.x - box.clientWidth / 2;
    box.scrollTop = height * this.focus.y - box.clientHeight / 2;
  }

  /** Starts a drag; false when there is nothing to pan. */
  pointerDown(clientX: number, clientY: number): boolean {
    const box = this.scroller;
    if (!box) return false;
    this.drag = {
      x: clientX,
      y: clientY,
      left: box.scrollLeft,
      top: box.scrollTop,
    };
    return true;
  }

  pointerMove(clientX: number, clientY: number): void {
    const box = this.scroller;
    if (!this.drag || !box) return;
    box.scrollLeft = this.drag.left - (clientX - this.drag.x);
    box.scrollTop = this.drag.top - (clientY - this.drag.y);
  }

  /** Ends a drag; a click without dragging zooms back out. */
  pointerUp(clientX: number, clientY: number): void {
    const drag = this.drag;
    const moved =
      !!drag && Math.hypot(clientX - drag.x, clientY - drag.y) > CLICK_SLOP;
    this.drag = null;
    if (!moved) this.zoomed = false;
  }
}
