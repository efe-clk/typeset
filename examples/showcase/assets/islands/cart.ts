// The cart: lists what the product buttons put on the channel.
import type { Island } from "typeset";
import { cart, type Item } from "./_cart";

const init: Island = (el, _props, { signal, lang }) => {
  const money = new Intl.NumberFormat(lang, { style: "currency", currency: "TRY" });
  // Screen readers read the new total.
  el.setAttribute("role", "status");
  const show = (items: Item[]) => {
    const total = items.reduce((sum, item) => sum + item.price, 0);
    el.textContent = `Sepette ${items.length} kitap var: ${money.format(total)}`;
  };
  if (cart.last) show(cart.last);
  cart.listen(show, { signal });
};

export default init;
