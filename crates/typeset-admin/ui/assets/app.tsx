// The panel's interface: the screen its address says, inside the shell.

import { render } from "preact";
import { useEffect } from "preact/hooks";

import { Overview } from "./_overview";
import { Shell } from "./_shell";
import { follow, t, useStore } from "./_store";

function App() {
  const title = useStore((state) => state.seen?.title);
  // Every text is drawn again in the other language.
  const lang = useStore((state) => state.lang);
  const isHere = location.pathname === "/";
  useEffect(() => {
    const screen = isHere ? t("Pano", "Overview") : t("Bulunamadı", "Not found");
    document.title = `${screen} · ${title || "Typeset"}`;
  }, [title, lang]);
  return <Shell>{isHere ? <Overview /> : <NoScreen />}</Shell>;
}

const NoScreen = () => (
  <div class="pad">
    <h1 class="state">{t("Böyle bir ekran yok.", "There is no such screen.")}</h1>
    <div class="acts">
      <a class="btn first" href="/">
        {t("Panoya dön", "To the overview")}
      </a>
    </div>
  </div>
);

const root = document.getElementById("app");
if (root) {
  follow();
  render(<App />, root);
}
