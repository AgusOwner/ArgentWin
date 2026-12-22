import { useEffect, useRef, useState } from "react";
import { Card } from "./controls";
import { applyWallpaper, applyWallpaperFile, clearWallpaper, loadWallpaperPreview, loadWallpaperSelection, pickWallpaper, wallpaperEngineRunning } from "./config";
import { WALLPAPERS } from "./wallpaper-catalog";

interface WallpaperTexts {
  wallpaperGalleryTitle: string;
  wallpaperGalleryHint: string;
  wallpaperApplyLabel: string;
  wallpaperApplying: string;
  wallpaperApplied: string;
  wallpaperApplyError: string;
  wallpaperNames: readonly string[];
  wallpaperFromPc: string;
  wallpaperFromPcLabel: string;
  wallpaperOff: string;
  wallpaperEngineHint: string;
  wallpaperFiles: string;
}

/** Marks the computer's own image tile while it is being applied. */
const FROM_PC = 0;
/** Marks the "off" tile while Windows' own desktop is being put back. */
const OFF = -1;

interface GalleryProps {
  texts: WallpaperTexts;
  /** A video or GIF plays: no picture is the one shown. */
  animated: boolean;
  /** A picture (or none) is set: an animated wallpaper has to go. */
  onApplied: (preview: string | null) => void;
  /** A video or GIF was picked: the shell plays it. */
  onAnimated: (path: string) => void;
}

/** Mounted only in Wallpapers. No polling, full-size image decoding or remote URLs. */
export function WallpaperGallery({ texts, animated, onApplied, onAnimated }: GalleryProps) {
  const [selected, setSelected] = useState<number | null>(null);
  const [pending, setPending] = useState<number | null>(null);
  const [failed, setFailed] = useState(false);
  const [applied, setApplied] = useState(false);
  const [engine, setEngine] = useState(false);
  const busy = useRef(false);
  const revision = useRef(0);
  const mounted = useRef(true);

  useEffect(() => {
    let alive = true;
    mounted.current = true;
    const current = revision.current;
    void (async () => {
      const running = await wallpaperEngineRunning().catch(() => false);
      if (!alive) return;
      setEngine(running);
      const id = await loadWallpaperSelection().catch(() => null);
      // Wallpaper Engine owns the wallpaper: ArgentWin's last pick is not
      // what is shown, so it is not marked.
      if (alive && revision.current === current && !running) setSelected(id);
    })();
    return () => { alive = false; mounted.current = false; };
  }, []);

  /** One change at a time: `action` sets the wallpaper and returns the
   * preview of it. */
  const apply = async (id: number, action: () => Promise<string | null>) => {
    // A ref closes the gap before React paints the disabled buttons.
    if (busy.current) return;
    busy.current = true;
    revision.current += 1;
    setPending(id);
    setFailed(false);
    setApplied(false);
    try {
      // Keep other Settings previews current even if the user has navigated away.
      onApplied(await action());
      if (mounted.current) { setSelected(id > 0 ? id : null); setApplied(true); }
    } catch {
      if (mounted.current) setFailed(true);
    } finally {
      busy.current = false;
      if (mounted.current) setPending(null);
    }
  };

  const choose = (id: number, preview: string) =>
    apply(id, async () => { await applyWallpaper(id, preview); return preview; });

  /** A file from the computer: Windows' dialog, then what its kind needs. */
  const chooseFromPc = async () => {
    if (busy.current) return;
    const picked = await pickWallpaper(texts.wallpaperFiles).catch(() => null);
    if (!picked) return;
    if (picked.moves) {
      setSelected(null);
      onAnimated(picked.path);
      return;
    }
    await apply(FROM_PC, async () => { await applyWallpaperFile(picked.path); return loadWallpaperPreview(); });
  };

  /** Windows' own desktop again: no wallpaper picture at all. */
  const chooseOff = () => apply(OFF, async () => { await clearWallpaper(); return null; });

  const chosen = animated ? null : selected;

  return <Card title={texts.wallpaperGalleryTitle}>
    <p className="wallpaper-hint">{texts.wallpaperGalleryHint}</p>
    <div className="wallpaper-grid">
      {WALLPAPERS.map(({ id, preview }) => {
        const name = texts.wallpaperNames[id - 1];
        return <button type="button" className="wallpaper-choice" key={id}
          data-wallpaper-id={id} title={name}
          aria-label={texts.wallpaperApplyLabel.replace("{name}", name)}
          aria-pressed={chosen === id} aria-busy={pending === id || undefined}
          disabled={pending !== null} onClick={() => choose(id, preview)}>
          <span className="wallpaper-image">
            <img src={preview} width="400" height="225" loading="lazy" decoding="async" alt="" />
            {chosen === id ? <span className="wallpaper-check" aria-hidden="true">
              <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="2"><path d="m4 8 2.5 2.5L12 5" /></svg>
            </span> : null}
            <span className="wallpaper-name" aria-hidden="true">{name}</span>
          </span>
        </button>;
      })}
      <button type="button" className="wallpaper-choice wallpaper-choice-wide" title={texts.wallpaperFromPcLabel}
        aria-label={texts.wallpaperFromPcLabel} aria-busy={pending === FROM_PC || undefined}
        disabled={pending !== null} onClick={() => void chooseFromPc()}>
        <span className="wallpaper-image wallpaper-pick">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <rect x="3.5" y="4.5" width="17" height="15" rx="3" /><circle cx="9" cy="10" r="1.6" /><path d="m4 17 5-4.5 4 3.5 2.5-2 4.5 3.5" />
          </svg>
          <span className="wallpaper-pick-label">{texts.wallpaperFromPc}</span>
        </span>
      </button>
      <button type="button" className="wallpaper-choice wallpaper-choice-wide" title={texts.wallpaperOff}
        aria-label={texts.wallpaperOff} aria-busy={pending === OFF || undefined}
        disabled={pending !== null} onClick={() => void chooseOff()}>
        <span className="wallpaper-image wallpaper-pick">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" aria-hidden="true">
            <circle cx="12" cy="12" r="8.5" /><path d="m6 18 12-12" />
          </svg>
          <span className="wallpaper-pick-label">{texts.wallpaperOff}</span>
        </span>
      </button>
    </div>
    <p className="wallpaper-status" role={failed ? "alert" : "status"}>
      {pending !== null ? texts.wallpaperApplying : failed ? texts.wallpaperApplyError : applied ? texts.wallpaperApplied : engine ? texts.wallpaperEngineHint : ""}
    </p>
  </Card>;
}
