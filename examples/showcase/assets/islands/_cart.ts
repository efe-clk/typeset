// What the product buttons and the cart tell each other.
import { channel } from "typeset";

export interface Item {
  id: string;
  title: string;
  price: number;
}

/** Everything in the cart; sent whole after each change. */
export const cart = channel<Item[]>("cart");
