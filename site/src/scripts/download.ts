// Fills the download section with the latest GitHub release: the right installer for the
// visitor's system on the big button, every other file in "Other systems". Cached for the
// session (GitHub allows 60 unauthenticated requests an hour per IP).
//
// Asset names come from scripts/package.* in the game repo:
//   lanternfall-<v>-windows-x86_64-setup.exe / .zip, -macos-universal.dmg / .zip,
//   -linux-x86_64.AppImage / .tar.gz

import { LATEST_API, REPO_URL } from "../lib/links";

type Kind = "windows-setup" | "windows-zip" | "macos-dmg" | "macos-zip" | "linux-appimage" | "linux-tar";
type Os = "windows" | "macos" | "linux" | "mobile" | "unknown";
type Asset = { name: string; url: string; size: number; kind: Kind };
type Release = { version: string; url: string; assets: Asset[] };

const KINDS: [Kind, RegExp][] = [
  ["windows-setup", /windows.*-setup\.exe$/i],
  ["windows-zip", /windows.*\.zip$/i],
  ["macos-dmg", /macos.*\.dmg$/i],
  ["macos-zip", /macos.*\.zip$/i],
  ["linux-appimage", /linux.*\.AppImage$/i],
  ["linux-tar", /linux.*\.tar\.gz$/i],
];
/** What each system gets on the big button, best first. */
const PREFERRED: Record<"windows" | "macos" | "linux", Kind[]> = {
  windows: ["windows-setup", "windows-zip"],
  macos: ["macos-dmg", "macos-zip"],
  linux: ["linux-appimage", "linux-tar"],
};
const OS_NAME = { windows: "Windows", macos: "macOS", linux: "Linux" };

function detectOs(): Os {
  const nav = navigator as Navigator & { userAgentData?: { platform?: string; mobile?: boolean } };
  const ua = navigator.userAgent;
  if (nav.userAgentData?.mobile || /Android|iPhone|iPad|iPod/i.test(ua)) return "mobile";
  // iPadOS reports itself as a Mac; a touch screen gives it away.
  if (/Macintosh/.test(ua) && navigator.maxTouchPoints > 1) return "mobile";
  const p = (nav.userAgentData?.platform || navigator.platform || ua).toLowerCase();
  if (p.includes("win")) return "windows";
  if (p.includes("mac")) return "macos";
  if (p.includes("linux") || p.includes("x11")) return "linux";
  return "unknown";
}

async function latest(): Promise<Release | "none"> {
  const KEY = "lf-release";
  try {
    const hit = sessionStorage.getItem(KEY);
    if (hit) {
      const { at, data } = JSON.parse(hit);
      if (Date.now() - at < 10 * 60_000) return data;
    }
  } catch {
    /* no cache */
  }
  const res = await fetch(LATEST_API, { headers: { Accept: "application/vnd.github+json" } });
  // 404: no published release yet.
  if (res.status === 404) return "none";
  if (!res.ok) throw new Error(`GitHub: ${res.status}`);
  const json = await res.json();
  const assets: Asset[] = [];
  for (const a of json.assets ?? []) {
    const kind = KINDS.find(([, re]) => re.test(a.name))?.[0];
    if (kind) assets.push({ name: a.name, url: a.browser_download_url, size: a.size, kind });
  }
  const data: Release = { version: String(json.tag_name).replace(/^v/, ""), url: json.html_url, assets };
  try {
    sessionStorage.setItem(KEY, JSON.stringify({ at: Date.now(), data }));
  } catch {
    /* fine */
  }
  return data;
}

const mb = (bytes: number) => `${(bytes / 1_048_576).toFixed(1)} MB`;
const fill = (s: string, args: Record<string, string>) => s.replace(/\{(\w+)\}/g, (m, k) => args[k] ?? m);

export async function initDownload() {
  const root = document.querySelector<HTMLElement>("[data-download]");
  if (!root) return;
  const primary = root.querySelector<HTMLAnchorElement>("[data-primary]")!;
  const label = root.querySelector<HTMLElement>("[data-primary-label]")!;
  const meta = root.querySelector<HTMLElement>("[data-meta]")!;
  const list = root.querySelector<HTMLUListElement>("[data-asset-list]")!;
  const kinds: Record<Kind, string> = JSON.parse(root.dataset.kinds!);
  const os = detectOs();

  if (os === "mobile") {
    const mobile = root.querySelector<HTMLElement>("[data-mobile]")!;
    mobile.hidden = false;
    root.querySelector<HTMLElement>(".primary")!.hidden = true;
    const share = mobile.querySelector<HTMLButtonElement>("[data-share]")!;
    const canShare = typeof navigator.share === "function";
    share.textContent = canShare ? share.dataset.labelShare! : share.dataset.labelCopy!;
    share.addEventListener("click", async () => {
      const url = location.href.split("#")[0];
      try {
        if (canShare) await navigator.share({ title: document.title, url });
        else {
          await navigator.clipboard.writeText(url);
          share.textContent = share.dataset.labelCopied!;
        }
      } catch {
        /* dismissed */
      }
    });
  }

  let release: Release | "none";
  try {
    release = await latest();
  } catch {
    meta.textContent = root.dataset.labelUnavailable!;
    primary.href = `${REPO_URL}/releases`;
    return;
  }

  if (release === "none") {
    meta.textContent = root.dataset.labelNotYet!;
    primary.href = REPO_URL;
    label.textContent = root.dataset.labelNotYetCta!;
    primary.querySelector("svg")?.remove();
    root.querySelector<HTMLElement>("[data-others]")!.hidden = true;
    return;
  }

  // Every file, for "Other systems and portable versions".
  list.replaceChildren(
    ...release.assets.map((a) => {
      const li = document.createElement("li");
      const link = document.createElement("a");
      link.href = a.url;
      link.textContent = kinds[a.kind];
      const size = document.createElement("span");
      size.className = "size";
      size.textContent = `  ${a.name} · ${mb(a.size)}`;
      li.append(link, size);
      return li;
    }),
  );

  const version = fill(root.dataset.labelVersion!, { version: release.version });
  const pick = os === "windows" || os === "macos" || os === "linux" ? PREFERRED[os].map((k) => release.assets.find((a) => a.kind === k)).find(Boolean) : undefined;
  if (pick && (os === "windows" || os === "macos" || os === "linux")) {
    primary.href = pick.url;
    label.textContent = fill(root.dataset.labelCta!, { os: OS_NAME[os] });
    meta.textContent = `${version} · ${pick.name} · ${mb(pick.size)}`;
  } else {
    primary.href = release.url;
    meta.textContent = version;
    (root.querySelector("[data-others]") as HTMLDetailsElement).open = true;
  }
}
