import type { Theme } from './types'

// Set by the backend before the page loads when the app was started with --screenshot.
// See `screenshot_flag` in src-tauri/src/tray.rs.

const FLAG = '__GOXLR_SPLIT_SCREENSHOT__'

type ScreenshotMode = { theme: Theme }

const flag: unknown = (window as unknown as Record<string, unknown>)[FLAG]

/** Null in the real app and in the browser preview. */
export const screenshotMode: ScreenshotMode | null =
  typeof flag === 'object' && flag !== null ? (flag as ScreenshotMode) : null
