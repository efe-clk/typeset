// The parts every screen is made of.

import type { ComponentChildren, RefObject } from "preact";
import { useEffect, useLayoutEffect, useRef, useState } from "preact/hooks";

/** Whether somebody asked for less motion. */
export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

export const Mark = ({ name }: { name: "cross" | "check" | "caret" }) => (
  <span class={`mark ${name}`} aria-hidden="true" />
);

/** Text of typeset or Typst, where `…` is code. */
export const Said = ({ text }: { text: string }) => (
  <>{text.split("`").map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part))}</>
);

/** Whether `is` has been so for a while: what ends at once is not shown. */
export function useSlow(is: boolean, ms = 250): boolean {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!is) return setSlow(false);
    const timer = setTimeout(() => setSlow(true), ms);
    return () => clearTimeout(timer);
  }, [is]);
  return is && slow;
}

// ---- Where the keyboard stands. ----

const CAN =
  "a[href], button:not(:disabled), input:not(:disabled), textarea:not(:disabled), [tabindex='0']";

/**
 * Remembers where an element stands. The function it returns gives the
 * keyboard back to it or, once it is gone, to the same place in the row
 * beside it.
 */
export function standing(el: HTMLElement | null, within: Element = document.body) {
  const steps: [up: Element, beside: (Element | null)[]][] = [];
  for (let e: Element | null = el; e && e !== within; e = e.parentElement) {
    steps.push([e, [e.nextElementSibling, e.previousElementSibling]]);
  }
  return () => {
    if (!el || el.isConnected) return el?.focus({ preventScroll: true });
    for (const [up, beside] of steps) {
      const at = [...up.querySelectorAll(CAN)].indexOf(el);
      for (const e of up.isConnected ? [up] : beside) {
        if (!e?.isConnected) continue;
        const all = [...e.querySelectorAll<HTMLElement>(CAN)];
        const to = [all[at], ...all, e as HTMLElement].find(
          (it) => it?.matches(CAN) && it.checkVisibility({ visibilityProperty: true }),
        );
        if (to) return to.focus({ preventScroll: true });
      }
    }
  };
}

/** Keeps the keyboard on the sheet when what it stood on goes away. */
export function keepPlace(sheet: HTMLElement) {
  let back = () => {};
  const note = (event: FocusEvent) => {
    back = standing(event.target as HTMLElement, sheet);
  };
  const watch = new MutationObserver(() => {
    if (document.activeElement === document.body) back();
  });
  sheet.addEventListener("focusin", note);
  watch.observe(sheet, { childList: true, subtree: true });
  return () => {
    sheet.removeEventListener("focusin", note);
    watch.disconnect();
  };
}

// ---- What opens beside a button, and over everything. ----

/**
 * A small sheet beside the button that opens it. Esc and a click elsewhere
 * close it; the keyboard goes back to the button. It lies in the top layer:
 * no part that moves or scrolls around it can carry it off.
 */
export function Pop({
  label,
  children,
  kind,
  end,
}: {
  label: ComponentChildren;
  children: (close: () => void) => ComponentChildren;
  /** The class of the button. */
  kind: string;
  /** It ends where the button ends. */
  end?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const close = () => {
    setOpen(false);
    button.current?.focus({ preventScroll: true });
  };
  useLayoutEffect(() => {
    const [sheet, from] = [box.current, button.current];
    if (!open || !sheet || !from) return;
    sheet.showPopover();
    const place = () => {
      const { left, right, top, bottom } = from.getBoundingClientRect();
      const { offsetWidth: w, offsetHeight: h } = sheet;
      const x = Math.max(10, Math.min(innerWidth - w - 10, end ? right - w : left));
      const isBelow = bottom + 6 + h < innerHeight - 8 || top < h + 10;
      const y = isBelow ? Math.min(bottom + 6, innerHeight - h - 8) : top - h - 6;
      sheet.style.left = `${x}px`;
      sheet.style.top = `${y}px`;
    };
    place();
    sheet.querySelector<HTMLElement>("input, button, a[href]")?.focus({ preventScroll: true });
    const away = (event: PointerEvent) => {
      const at = event.target as Node;
      if (!sheet.contains(at) && !from.contains(at)) setOpen(false);
    };
    document.addEventListener("pointerdown", away, true);
    addEventListener("resize", place);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      removeEventListener("resize", place);
    };
  }, [open]);
  const escape = (event: KeyboardEvent) => {
    if (!open || event.key !== "Escape") return;
    event.stopPropagation();
    event.preventDefault();
    close();
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        class={kind}
        aria-expanded={open}
        aria-haspopup="dialog"
        onKeyDown={escape}
        onClick={() => setOpen(!open)}
      >
        {label}
      </button>
      {open && (
        <div ref={box} popover="manual" class="pop" role="dialog" onKeyDown={escape}>
          {children(close)}
        </div>
      )}
    </>
  );
}

/** A dialog; the keyboard goes back to where it was. */
export function Dialog({
  children,
  close,
  label,
  kind,
}: {
  children: ComponentChildren;
  close: () => void;
  label: string;
  kind: string;
}) {
  const box = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const back = standing(document.activeElement as HTMLElement | null);
    box.current?.showModal();
    box.current?.querySelector<HTMLElement>("[data-first]")?.focus();
    return back;
  }, []);
  return (
    <dialog
      ref={box}
      class={kind}
      aria-label={label}
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
      onClick={(event) => {
        if (event.target === box.current) close();
      }}
    >
      <div class="in">{children}</div>
    </dialog>
  );
}

// ---- Movement: what changes its place travels there. ----

/**
 * Moves the children with `data-key` from where they were to where they are
 * after a change of `deps`. Call the second function just before that.
 */
export function useFlip<T extends HTMLElement>(deps: unknown[]): [RefObject<T | null>, () => void] {
  const ref = useRef<T>(null);
  const was = useRef(new Map<string, DOMRect>());
  const keyed = () => [...(ref.current?.querySelectorAll<HTMLElement>("[data-key]") ?? [])];
  useLayoutEffect(() => {
    for (const el of still() ? [] : keyed()) {
      const a = was.current.get(el.dataset.key ?? "");
      const b = el.getBoundingClientRect();
      if (!a || b.top > innerHeight + 300) continue;
      if (Math.abs(a.x - b.x) < 1 && Math.abs(a.y - b.y) < 1) continue;
      const from = `translate(${a.x - b.x}px, ${a.y - b.y}px)`;
      el.animate([{ transform: from }, { transform: "none" }], {
        duration: 380,
        easing: "cubic-bezier(.2,.7,.2,1)",
      });
    }
    was.current.clear();
  }, deps);
  const keep = () => {
    was.current = new Map(keyed().map((el) => [el.dataset.key ?? "", el.getBoundingClientRect()]));
  };
  return [ref, keep];
}
