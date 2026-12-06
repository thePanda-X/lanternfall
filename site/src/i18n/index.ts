import { en, type Dict } from "./en";
import { es } from "./es";
import { ptBr } from "./pt-br";

export type Locale = "en" | "es" | "pt-br";

export const LOCALES: { code: Locale; name: string; dict: Dict }[] = [
  { code: "en", name: "English", dict: en },
  { code: "es", name: "Español", dict: es },
  { code: "pt-br", name: "Português (Brasil)", dict: ptBr },
];

export function dict(locale: Locale): Dict {
  return LOCALES.find((l) => l.code === locale)!.dict;
}

/** The home page of a locale: "/", "/es/", "/pt-br/". */
export function homePath(locale: Locale): string {
  return locale === "en" ? "/" : `/${locale}/`;
}

/** The locale of a game screenshot folder (src/assets/shots/<folder>). */
export function shotFolder(locale: Locale): string {
  return locale === "pt-br" ? "pt-BR" : locale;
}

/** "{os}" placeholders filled in. */
export function fill(text: string, args: Record<string, string>): string {
  return text.replace(/\{(\w+)\}/g, (m, k: string) => args[k] ?? m);
}

const escape = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

/**
 * The copy's tiny markup as HTML: `code`, **bold**, *italics* and [links](https://...).
 * Everything else is escaped, so only our own strings ever reach set:html.
 */
export function rich(text: string): string {
  return escape(text)
    .replace(/`([^`]+)`/g, "<code>$1</code>")
    .replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>")
    .replace(/\*([^*]+)\*/g, "<em>$1</em>")
    .replace(/\[([^\]]+)\]\((https:\/\/[^)\s]+)\)/g, '<a href="$2" rel="noopener" target="_blank">$1</a>');
}
