// The panel's interface. Its screens come with the approved design (19.2);
// until then it shows how the site's last build went.

import { render } from "preact";
import { useEffect, useState } from "preact/hooks";

import { type Build, listen, status } from "./_api";

function App() {
  const [site, setSite] = useState("");
  const [build, setBuild] = useState<Build>();
  useEffect(() => {
    void status().then((status) => setSite(status.site_url));
    return listen({ build: setBuild, changed() {}, connected() {} });
  }, []);
  return (
    <main>
      <h1>Typeset</h1>
      <p>
        <a href={site}>{site}</a>
      </p>
      {build && (
        <p id="build" data-state={build.state}>
          {build.state}: {build.pages} pages, {build.errors.length} errors, {build.warnings.length}{" "}
          warnings, {build.elapsed_ms} ms
        </p>
      )}
    </main>
  );
}

const root = document.getElementById("app");
if (root) render(<App />, root);
