import { createContext } from "react";

/** Opens the sheet to jot something down. The app provides it, so that it works on any screen. */
export const JotContext = createContext<() => void>(() => {});
