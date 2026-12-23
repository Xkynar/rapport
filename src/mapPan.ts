// Ways to move around the Landscape that never pick anything up, for when you are
// zoomed into a box and there is no empty ground left to grab:
// - hold the middle mouse button (the wheel) and drag;
// - hold Space and drag with the left button;
// - scroll with two fingers on a trackpad (pinch still zooms, and a mouse wheel
//   still zooms, as does ⌘/Ctrl + scroll).
// Left-drag keeps its meaning: on empty ground it pans, on a box or person it moves it.
//
// Cytoscape listens on its own container, so these listeners sit on the window in
// the capture phase and stop the event before Cytoscape sees it.
import type { Core } from "cytoscape";

const typing = (t: EventTarget | null) =>
  t instanceof HTMLElement && (t.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName));

// A trackpad sends pixel deltas that browsers report as wheelDelta = -3 × delta, and
// often sideways movement; a mouse wheel sends notches that don't fit that rule.
// One gesture keeps the verdict of its first event, so a flick doesn't half-zoom.
export function isTrackpad(e: WheelEvent & { wheelDeltaY?: number }): boolean {
  if (e.deltaMode !== 0) return false;
  if (e.deltaX !== 0 && !e.shiftKey) return true;
  if (e.wheelDeltaY) return e.wheelDeltaY === -3 * e.deltaY;
  return false;
}

export function attachPan(cy: Core, el: HTMLElement): () => void {
  let space = false; // Space is held
  let over = false; // the pointer is over the map
  let drag: { x: number; y: number } | null = null;
  let gesture: { trackpad: boolean; at: number } | null = null;

  const inMap = (t: EventTarget | null) => t instanceof Node && el.contains(t);
  const cursor = () => {
    el.classList.toggle("pan-ready", space && over && !drag);
    el.classList.toggle("panning", !!drag);
  };
  const swallow = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };

  const down = (e: MouseEvent) => {
    if (!inMap(e.target)) return;
    if (e.button === 1 || (e.button === 0 && space)) {
      swallow(e);
      drag = { x: e.clientX, y: e.clientY };
      cursor();
    }
  };
  const move = (e: MouseEvent) => {
    over = inMap(e.target) || (drag !== null);
    if (!drag) { cursor(); return; }
    swallow(e);
    cy.panBy({ x: e.clientX - drag.x, y: e.clientY - drag.y });
    drag = { x: e.clientX, y: e.clientY };
  };
  const up = (e: MouseEvent) => {
    if (!drag) return;
    swallow(e);
    drag = null;
    cursor();
  };
  // A middle click would otherwise open links or paste on some systems.
  const aux = (e: MouseEvent) => { if (e.button === 1 && inMap(e.target)) swallow(e); };

  const keydown = (e: KeyboardEvent) => {
    if (e.code !== "Space" || typing(e.target) || !over) return;
    e.preventDefault(); // no page scroll, no button press
    if (!space) { space = true; cursor(); }
  };
  const keyup = (e: KeyboardEvent) => {
    if (e.code !== "Space") return;
    space = false;
    cursor();
  };
  const blur = () => { space = false; drag = null; cursor(); };

  const wheel = (e: WheelEvent) => {
    if (!inMap(e.target) || e.ctrlKey || e.metaKey) return; // pinch and ⌘-scroll zoom
    const now = performance.now();
    if (!gesture || now - gesture.at > 200) gesture = { trackpad: isTrackpad(e), at: now };
    gesture.at = now;
    if (!gesture.trackpad) return; // a mouse wheel zooms, as before
    swallow(e);
    cy.panBy({ x: -e.deltaX, y: -e.deltaY });
  };

  const opts = { capture: true } as const;
  window.addEventListener("mousedown", down, opts);
  window.addEventListener("mousemove", move, opts);
  window.addEventListener("mouseup", up, opts);
  window.addEventListener("auxclick", aux, opts);
  window.addEventListener("keydown", keydown, opts);
  window.addEventListener("keyup", keyup, opts);
  window.addEventListener("blur", blur);
  window.addEventListener("wheel", wheel, { capture: true, passive: false });
  return () => {
    window.removeEventListener("mousedown", down, opts);
    window.removeEventListener("mousemove", move, opts);
    window.removeEventListener("mouseup", up, opts);
    window.removeEventListener("auxclick", aux, opts);
    window.removeEventListener("keydown", keydown, opts);
    window.removeEventListener("keyup", keyup, opts);
    window.removeEventListener("blur", blur);
    window.removeEventListener("wheel", wheel, { capture: true });
    el.classList.remove("pan-ready", "panning");
  };
}
