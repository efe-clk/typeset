// The runtime of islands (`island()`), on pages that have one: loads each
// island's script when its strategy says so and gives it the element.
// Published without the comments and indentation; keep statements on whole
// lines and strings on one line. Its size is tested.
const ISLAND = "[data-island]";
const READY = "data-island-ready";
const FAILED = "data-island-error";
// What is known of each started island: its AbortController, its cleanup
// function, its first HTML, whether it asked for the signal.
const started = new Map();
const base = new URL("../..", import.meta.url).pathname;

const props = (el) => {
  const id = el.dataset.props;
  return id ? JSON.parse(document.getElementById("typeset-props-" + id).textContent) : {};
};

const start = async (el) => {
  if (started.has(el)) return;
  const src = el.dataset.island;
  const abort = new AbortController();
  const state = { abort, html: el.innerHTML };
  started.set(el, state);
  const lang = el.closest("[lang]")?.lang ?? "";
  const ctx = {
    get signal() {
      state.signal = true;
      return abort.signal;
    },
    lang,
    baseUrl: base,
    id: el.id,
    initialHtml: state.html,
  };
  try {
    const { default: init } = await import(src);
    if (typeof init !== "function") throw new Error("its default export is not a function");
    state.stop = await init(el, props(el), ctx);
    el.setAttribute(READY, "");
  } catch (error) {
    el.setAttribute(FAILED, "");
    console.error("typeset: the island " + src + " failed", el, error);
    el.dispatchEvent(new CustomEvent("typeset:island-error", { bubbles: true, detail: error }));
  }
  // Islands inside this one wait for it.
  find(el);
};

// Loads on the first sign of use. A click that comes before the island is
// ready is held and given again, to what is then at its place.
const interaction = (el) => {
  const signs = ["pointerenter", "focusin", "click"];
  const ready = () => el.hasAttribute(READY) || el.hasAttribute(FAILED);
  let held;
  const on = async (event) => {
    if (event.type === "click" && !ready()) {
      event.preventDefault();
      event.stopImmediatePropagation();
      const first = !held;
      held = event;
      if (!first) return;
    }
    await start(el);
    const wait = () => {
      if (!ready()) return void setTimeout(wait, 10);
      for (const sign of signs) el.removeEventListener(sign, on, true);
      const click = held;
      held = null;
      if (!click) return;
      const now = document.elementFromPoint(click.clientX, click.clientY);
      (click.target.isConnected ? click.target : el.contains(now) ? now : el).click();
    };
    wait();
  };
  for (const sign of signs) el.addEventListener(sign, on, true);
};

const schedule = (el) => {
  const { load, margin, timeout } = el.dataset;
  const go = () => start(el);
  if (load === "idle") {
    const idle = window.requestIdleCallback ?? ((run) => setTimeout(run, 200));
    idle(go, timeout ? { timeout: +timeout } : undefined);
  } else if (load === "visible") {
    const seen = (entries) => {
      if (!entries.some((entry) => entry.isIntersecting)) return;
      observer.disconnect();
      go();
    };
    const observer = new IntersectionObserver(seen, { rootMargin: margin ?? "0px" });
    observer.observe(el);
  } else if (load === "interaction") {
    interaction(el);
  } else if (load.startsWith("media(")) {
    const media = matchMedia(load.slice(6, -1));
    if (media.matches) go();
    else media.addEventListener("change", go, { once: true });
  } else if (load !== "manual") {
    go();
  }
};

// The islands in `root` that are not inside another island of it.
const find = (root) => {
  for (const el of root.querySelectorAll(ISLAND)) {
    const outer = el.parentElement.closest(ISLAND);
    if (!outer || outer === root) schedule(el);
  }
};

// `hydrate(el)` of the `typeset` module, for `load: "manual"`.
document.addEventListener("typeset:hydrate", (event) => start(event.target));
// `typeset dev` replaces islands whose script changed.
document.addEventListener("typeset:dev", (event) => event.detail(started, start));
find(document);
