const BTN_BASE =
  'inline-flex items-center justify-center gap-1.5 rounded-control font-medium whitespace-nowrap transition-colors disabled:opacity-40 disabled:pointer-events-none'
const BTN = `${BTN_BASE} h-8 px-3 text-body`
/** In a card header or the title bar, beside caption-sized text. */
const BTN_SMALL = `${BTN_BASE} h-7 px-2.5 text-caption`

/** The main action is filled with ink, as the selected view is. Blue stays for sound and links. */
const PRIMARY = 'bg-ink text-on-ink hover:bg-ink/85 active:bg-ink/75'
const SECONDARY = 'border border-edge bg-solid text-ink hover:bg-raised-soft active:bg-raised'

export const btnPrimary = `${BTN} ${PRIMARY}`
/** In the 44px title bar, where a full-height button would crowd the window buttons. */
export const btnPrimarySmall = `${BTN_SMALL} ${PRIMARY}`
export const btnSecondary = `${BTN} ${SECONDARY}`
export const btnSecondarySmall = `${BTN_SMALL} ${SECONDARY}`
export const btnGhostSmall = `${BTN_SMALL} border border-edge text-ink hover:bg-raised-soft active:bg-raised`
/** Remove, before it asks: calm at rest, a soft clean red under the pointer so it reads as a removal. */
export const btnRemoveSmall = `${BTN_SMALL} border border-edge bg-solid text-ink hover:border-danger/45 hover:bg-danger/8 hover:text-danger active:bg-danger/15`
/** An action that starts something over, such as Run setup again: a light blue under the pointer. */
export const btnRestart = `${BTN} border border-edge bg-solid text-ink hover:border-accent/45 hover:bg-accent/8 hover:text-accent active:bg-accent/15`
/** The second step of a removal: same place, now asking. */
export const btnDangerSmall = `${BTN_SMALL} bg-danger text-on-danger hover:bg-danger/90 active:bg-danger/80`

/** A card: a step lighter than the window, with a quiet edge. */
const CARD = 'border border-edge bg-surface shadow-card'
export const panel = `rounded-panel ${CARD}`
export const label = 'text-caption font-medium text-ink-muted'
export const hint = 'text-caption text-ink-faint'
/** A list that cannot be used right now, dimmed like any disabled control. */
export const dimmed = 'opacity-40'

export const chip =
  'inline-flex h-6 items-center gap-1 rounded-full border px-2 font-mono text-caption whitespace-nowrap'
export const chipProblem = 'border-warning/50 bg-surface text-warning'

/** Status: a coloured dot and a few words in a box shaped like the bar's buttons. The dot carries the state. */
export const pill =
  'inline-flex h-7 min-w-0 items-center gap-2 rounded-control border border-edge bg-solid px-2.5 text-caption font-medium text-ink'

/** One choice out of a few, all visible: the view switch. */
export const segmented = 'relative inline-grid shrink-0 rounded-control bg-raised p-0.5'
export const segment =
  'relative h-6 min-w-14 rounded-[6px] px-3 text-caption font-medium transition-colors disabled:pointer-events-none'
/** The selection, drawn under the labels. It slides; it does not jump. */
export const segmentThumb = 'absolute top-0.5 bottom-0.5 left-0.5 rounded-[6px] transition-transform duration-150 ease-out'
export const segmentOn = 'bg-solid shadow-[0_1px_2px_rgb(0_0_0/0.15)]'
/** The one switch that matters most on screen, the view: filled with ink. */
export const segmentOnStrong = 'bg-view-on shadow-view'
/** The default choice, selected: present but quiet, so real choices stand out down a list. */
export const segmentOnQuiet = 'bg-raised'
export const segmentOff = 'text-ink-muted hover:text-ink'

/** On or off, applied at once. */
export const switchTrack =
  'relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:opacity-40 disabled:pointer-events-none'
export const switchTrackOn = 'bg-success'
export const switchTrackOff = 'bg-switch-off'
export const switchKnob =
  'absolute top-0.5 left-0.5 size-4 rounded-full bg-white shadow-float transition-transform'
export const switchKnobOn = 'translate-x-4'
export const switchKnobOff = ''

/** A live level: a thin track with a fill whose width is set inline. */
export const meterTrack = 'h-1.5 w-full overflow-hidden rounded-full bg-track'
export const meterFill = 'h-full rounded-full bg-accent transition-[width] duration-100 ease-linear'
/** Where the fader is. No easing: it follows a hand, and easing would read as lag. */
export const faderFill = 'h-full rounded-full'
/** The sound itself. The meter loop writes its width every frame, so no CSS transition: it would only add lag. */
export const levelFill = 'rounded-full bg-accent'
/** An output with nothing on it yet says what it is for. */
export const dropHint =
  'grid min-h-16 place-items-center rounded-control border border-dashed border-switch-off px-2 py-3 text-center text-caption text-ink-faint'
/** Text-only action inside a row, smaller than any button. */
export const linkButton = 'rounded-[4px] text-caption font-medium text-accent underline-offset-2 hover:underline'
export const linkButtonMuted = 'rounded-[4px] text-caption text-ink-muted underline-offset-2 hover:text-ink hover:underline'

export const strip = `flex min-h-0 min-w-0 flex-col gap-3 rounded-panel ${CARD} p-3 transition-colors`
/** A strip that would take the app being dragged. */
export const stripTarget = 'border-accent bg-accent/5'
/** The top of a strip: the name on the fader's display, and the channel under it. */
export const stripName = 'text-title leading-[22px] font-semibold tracking-[-0.01em] wrap-break-word line-clamp-2'
/** Says "muted" from across the room: an amber disc with the icon, beside the channel name. */
export const muteBadge = 'grid size-7 shrink-0 place-items-center rounded-full bg-warning/15 text-warning'
export const stripSub = 'truncate text-caption text-ink-faint'
/** Never cut short: on the narrowest strip it reaches in under the mute badge. */
export const stripStillMuted = 'whitespace-nowrap text-caption font-medium text-warning'
/** Two lines in one place, one fading into the other, so nothing moves. */
export const subLine = 'col-start-1 row-start-1 transition-opacity duration-300 ease-out'

/** An app sitting on a strip: a small card of its own. Names wrap to two lines rather than clip. */
export const appChip =
  'group flex min-h-9 w-full min-w-0 items-center gap-2 rounded-[8px] border border-line bg-raised-soft px-2 py-1 text-left transition-colors hover:border-edge hover:bg-raised active:bg-raised'
export const scrim = 'absolute inset-0 z-20 grid place-items-center overflow-y-auto bg-black/30 p-4'
export const dialog = 'flex w-full max-w-md flex-col gap-4 rounded-dialog border border-edge bg-solid p-5 shadow-float'
export const btnIcon =
  'grid size-7 shrink-0 place-items-center rounded-control text-ink-muted transition-colors hover:bg-raised hover:text-ink'

/** One choice in a short list of big targets. */
export const choice =
  'flex h-11 w-full items-center gap-3 rounded-control border border-edge bg-choice px-3 text-left transition-colors hover:bg-choice-hover active:bg-choice-hover'

/** A row on a strip that is an action, not an app: quiet apps, add app. */
export const stripAction =
  'flex min-h-8 w-full min-w-0 items-center gap-2 rounded-control px-1.5 py-1 text-left text-ink-muted transition-colors hover:bg-raised hover:text-ink'
export const chipName = 'text-body leading-[18px] font-medium wrap-break-word line-clamp-2'
export const ghostChip =
  'flex w-full min-w-0 flex-col gap-1 rounded-control border border-dashed border-switch-off px-1.5 py-1.5'
/** Placed with position: fixed from the chip's own rectangle, so no scroll area can crop it. */
export const menu = 'fixed z-30 rounded-panel border border-edge bg-solid p-1 shadow-float'
export const menuItem =
  'flex h-10 w-full items-center gap-2 rounded-control px-2 text-left transition-colors hover:bg-raised'
