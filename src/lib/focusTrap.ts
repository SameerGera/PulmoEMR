import type { KeyboardEvent } from "react";

export function trapTab(event: KeyboardEvent<HTMLElement>): void {
  if (event.key !== "Tab") {
    return;
  }
  const nodes = Array.from(
    event.currentTarget.querySelectorAll<HTMLElement>("button, input, select, textarea"),
  ).filter((node) => !node.hasAttribute("disabled"));
  const first = nodes[0];
  const last = nodes[nodes.length - 1];
  if (!first || !last) {
    return;
  }
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}
