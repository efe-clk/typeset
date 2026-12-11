// A bar chart drawn from the data the page gives (`data("satislar", ...)`
// in content/rehber/betikler.typ). It replaces the page's table; without
// scripts, the table stays.
import { data } from "typeset";
import { el } from "./_dom";

interface Sales {
  title: string;
  months: string[];
  values: number[];
}

const SVG = "http://www.w3.org/2000/svg";

function svg(tag: string, attrs: Record<string, string | number>): SVGElement {
  const node = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attrs)) {
    node.setAttribute(name, String(value));
  }
  return node;
}

function chart(sales: Sales): SVGElement {
  const width = 480;
  const height = 200;
  const bar = width / sales.values.length;
  const max = Math.max(...sales.values);
  const root = svg("svg", {
    viewBox: `0 0 ${width} ${height + 24}`,
    role: "img",
    "aria-label": sales.title,
  });
  sales.values.forEach((value, i) => {
    const h = (value / max) * height;
    root.append(
      svg("rect", { x: i * bar + 8, y: height - h, width: bar - 16, height: h }),
    );
    const label = svg("text", { x: i * bar + bar / 2, y: height + 18 });
    label.textContent = sales.months[i] ?? "";
    root.append(label);
  });
  return root;
}

const target = document.getElementById("grafik");
if (target) {
  const sales = data<Sales>("satislar");
  target.replaceChildren(el("figure", {}, chart(sales), el("figcaption", {}, sales.title)));
  target.dataset.drawn = "true";
}
