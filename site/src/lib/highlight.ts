// A tiny build-time highlighter for the site's few code snippets, in the game editor's
// colors (see .tok-* in global styles). Not a parser: good enough for short, known code.

export type Lang = "rust" | "python" | "javascript" | "cpp";

const KEYWORDS: Record<Lang, string[]> = {
  rust: ["fn", "let", "mut", "use", "pub", "struct", "enum", "impl", "match", "if", "else", "for", "in", "while", "loop", "return"],
  python: ["def", "return", "if", "else", "for", "in", "import", "from", "class", "None", "True", "False"],
  javascript: ["const", "let", "var", "function", "return", "if", "else", "for", "of", "new"],
  cpp: ["auto", "const", "int", "return", "if", "else", "for", "include"],
};

const escape = (s: string) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

/** One line of code as HTML with <span class="tok-..."> tokens. */
export function highlightLine(line: string, lang: Lang): string {
  const comment = lang === "python" ? "#" : "//";
  const rules: [RegExp, string][] = [
    [new RegExp(`^${comment === "#" ? "#" : "\\/\\/"}.*`), "comment"],
    [/^"(?:[^"\\]|\\.)*"/, "string"],
    [/^[A-Za-z_][A-Za-z0-9_]*!/, "macro"],
    [/^[A-Za-z_][A-Za-z0-9_]*(?=\()/, "func"],
    [/^[A-Z][A-Za-z0-9_]*/, "type"],
    [/^[A-Za-z_][A-Za-z0-9_]*/, "word"],
    [/^\d+/, "number"],
    [/^\s+/, "space"],
    [/^./, "punct"],
  ];
  let out = "";
  let rest = line;
  while (rest.length) {
    for (const [re, kind] of rules) {
      const m = re.exec(rest);
      if (!m) continue;
      const text = m[0];
      let cls = kind;
      if (kind === "word") cls = KEYWORDS[lang].includes(text) ? "keyword" : lang === "cpp" && text === "std" ? "type" : "";
      if (kind === "space" || kind === "punct") cls = "";
      // A string's {placeholders} are Rust format arguments: show them like the editor does.
      const html =
        kind === "string" && lang === "rust"
          ? escape(text).replace(/\{([a-z_]+)\}/g, '<span class="tok-format">{$1}</span>')
          : escape(text);
      out += cls ? `<span class="tok-${cls}">${html}</span>` : html;
      rest = rest.slice(text.length);
      break;
    }
  }
  return out;
}
