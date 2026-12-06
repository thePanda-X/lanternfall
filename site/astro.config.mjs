// @ts-check
import { defineConfig } from "astro/config";
import sitemap from "@astrojs/sitemap";

export default defineConfig({
  site: "https://rust.panda-studio.net",
  i18n: {
    defaultLocale: "en",
    locales: ["en", "es", "pt-br"],
    routing: { prefixDefaultLocale: false },
  },
  integrations: [
    sitemap({
      i18n: { defaultLocale: "en", locales: { en: "en", es: "es-ES", "pt-br": "pt-BR" } },
    }),
  ],
  vite: {
    // Sprites and screenshots are imported straight from the game's folders (../assets,
    // ../store), so the site never drifts from the game's art.
    server: { fs: { allow: [".."] } },
  },
});
