// The game's sprite sheets, imported straight from ../assets so the site uses the same art.
// Frame sizes mirror each sheet's .json next to it in assets/sprites/.
import type { ImageMetadata } from "astro";
import crab from "../../../assets/sprites/crab.png";
import boat from "../../../assets/sprites/boat.png";
import beacon from "../../../assets/sprites/beacon.png";
import lighthouse from "../../../assets/sprites/lighthouse.png";
import keeper from "../../../assets/sprites/keeper.png";
// The app icon (a lit beacon), the site's brand mark like the game's window/taskbar icon.
import appIcon from "../../../art/icon/lanternfall.png";
import iconAutoPairs from "../../../assets/sprites/icon_auto_pairs.png";
import iconErrorLens from "../../../assets/sprites/icon_error_lens.png";
import iconCompletion from "../../../assets/sprites/icon_completion.png";
import iconLiveCheck from "../../../assets/sprites/icon_live_check.png";

export type Sheet = { img: ImageMetadata; w: number; h: number; cols: number; rows: number };

const sheet = (img: ImageMetadata, w: number, h: number): Sheet => ({
  img,
  w,
  h,
  cols: Math.round(img.width / w),
  rows: Math.round(img.height / h),
});

export const SPRITES = {
  crab: sheet(crab, 16, 16),
  boat: sheet(boat, 32, 32),
  beacon: sheet(beacon, 16, 48),
  lighthouse: sheet(lighthouse, 32, 64),
  keeper: sheet(keeper, 16, 24),
  appIcon: sheet(appIcon, 32, 32),
};

/** Editor upgrade icons by upgrade id (only the ones the site reveals). */
export const UPGRADE_ICONS: Record<string, Sheet> = {
  auto_pairs: sheet(iconAutoPairs, 32, 32),
  error_lens: sheet(iconErrorLens, 32, 32),
  completion: sheet(iconCompletion, 32, 32),
  live_check: sheet(iconLiveCheck, 32, 32),
};
