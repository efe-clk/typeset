// The "Sepete ekle" button of a product: a plain TypeScript island. Its
// props are the product.
import type { Island } from "typeset";
import { cart, type Item } from "./_cart";

const init: Island<Item> = (el, item, { signal }) => {
  const add = () => cart.send([...(cart.last ?? []), item]);
  el.querySelector("button")?.addEventListener("click", add, { signal });
};

export default init;
