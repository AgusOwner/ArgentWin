import { useEffect, useState, type CSSProperties, type KeyboardEvent, type PointerEvent } from "react";
import { type Config, type Palette, type Patch } from "./config";
import type { Texts } from "./i18n";

/** Quick choices. */
const SWATCHES = ["#d32f2f", "#f57c00", "#fbc02d", "#388e3c", "#00897b", "#1e88e5", "#5e35b1", "#d81b60", "#ffffff", "#101014"];

/** Each colour the user can set, and the palette role it shows while automatic. */
const SLOTS = [
  { key: "sourceColor", role: "primary", text: "colourMain" },
  { key: "customSecondary", role: "secondary", text: "colourSecondary" },
  { key: "customTertiary", role: "tertiary", text: "colourTertiary" },
  { key: "customSurface", role: "surface", text: "colourSurface" },
  { key: "customText", role: "onSurface", text: "colourText" },
] as const;

type Hsv = { h: number; s: number; v: number };
const HEX = /^#[0-9a-f]{6}$/i;
const clamp = (v: number) => Math.min(1, Math.max(0, v));

/** `keepHue`: greys have none, so the one in use stays. */
export function hexToHsv(hex: string, keepHue = 0): Hsv {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
  const v = Math.max(r, g, b);
  const d = v - Math.min(r, g, b);
  if (d === 0) return { h: keepHue, s: 0, v };
  const h = v === r ? (g - b) / d : v === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { h: ((h * 60) + 360) % 360, s: d / v, v };
}

export function hsvToHex({ h, s, v }: Hsv): string {
  const channel = (n: number) => {
    const k = (n + h / 60) % 6;
    return Math.round((v - v * s * Math.max(0, Math.min(k, 4 - k, 1))) * 255).toString(16).padStart(2, "0");
  };
  return `#${channel(5)}${channel(3)}${channel(1)}`;
}

interface ColourEditorProps {
  t: Texts;
  theme: Config["theme"];
  palette: Palette | null;
  change: (patch: Patch<Config>) => void;
}

export function ColourEditor({ t, theme, palette, change }: ColourEditorProps) {
  const [chosen, setChosen] = useState(0);
  const slot = SLOTS[chosen];
  const valueOf = ({ key, role }: typeof SLOTS[number]) => {
    const own = theme[key] ?? "";
    return HEX.test(own) ? own : palette?.[role] ?? "#9ccbfb";
  };
  const value = valueOf(slot).toLowerCase();
  const automatic = slot.key !== "sourceColor" && !HEX.test(theme[slot.key] ?? "");

  const [hsv, setHsv] = useState(() => hexToHsv(value));
  const [typed, setTyped] = useState(value);
  // Follow the colour when it changes elsewhere, without losing the hue of a grey.
  useEffect(() => {
    setHsv((now) => hsvToHex(now) === value ? now : hexToHsv(value, now.h));
    setTyped(value);
  }, [value]);

  const save = (colour: string) => change({ theme: { source: "custom", [slot.key]: colour } });
  const pick = (next: Hsv) => { setHsv(next); save(hsvToHex(next)); };
  const point = (event: PointerEvent<HTMLDivElement>) => {
    const box = event.currentTarget.getBoundingClientRect();
    pick({ h: hsv.h, s: clamp((event.clientX - box.left) / box.width), v: clamp(1 - (event.clientY - box.top) / box.height) });
  };
  const nudge = (event: KeyboardEvent) => {
    const step = event.shiftKey ? 0.1 : 0.02;
    const [ds, dv] = ({ ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] } as Record<string, number[]>)[event.key] ?? [];
    if (ds === undefined) return;
    event.preventDefault();
    pick({ h: hsv.h, s: clamp(hsv.s + ds), v: clamp(hsv.v + dv) });
  };

  return (
    <div className="colour-editor" style={{ "--hue": hsv.h, "--c": value } as CSSProperties}>
      <div className="colour-slots" role="radiogroup" aria-label={t.customColours}>
        {SLOTS.map((item, i) => (
          <button key={item.key} type="button" role="radio" aria-checked={i === chosen} className="chip colour-slot"
            data-auto={item.key !== "sourceColor" && !theme[item.key]} onClick={() => setChosen(i)}>
            <i style={{ "--c": valueOf(item) } as CSSProperties} />{t[item.text]}
          </button>
        ))}
      </div>
      <div className="colour-shade" role="slider" tabIndex={0} aria-label={t.colourShade}
        aria-valuenow={Math.round(hsv.s * 100)} aria-valuetext={`${Math.round(hsv.s * 100)}%, ${Math.round(hsv.v * 100)}%`}
        onKeyDown={nudge}
        onPointerDown={(event) => { event.currentTarget.setPointerCapture(event.pointerId); point(event); }}
        onPointerMove={(event) => { if (event.currentTarget.hasPointerCapture(event.pointerId)) point(event); }}>
        <span className="colour-shade-dot" style={{ left: `${hsv.s * 100}%`, top: `${(1 - hsv.v) * 100}%` }} />
      </div>
      <input className="colour-hue" type="range" min={0} max={359} aria-label={t.colourHue} value={Math.round(hsv.h)}
        // A grey or black shows no hue: give it enough to see what is being chosen.
        onChange={(event) => pick({ h: Number(event.target.value), s: hsv.s || 0.7, v: hsv.v || 0.7 })} />
      <div className="colour-choices" role="radiogroup" aria-label={t[slot.text]}>
        {SWATCHES.map((colour) => (
          <button key={colour} type="button" aria-label={colour} aria-checked={!automatic && value === colour} role="radio"
            className="colour-choice" style={{ background: colour, "--c": colour } as CSSProperties} onClick={() => save(colour)} />
        ))}
      </div>
      <div className="colour-foot">
        <input className="text-input" aria-label={t.colourHex} spellCheck={false} maxLength={7} value={typed}
          aria-invalid={!HEX.test(typed)}
          onBlur={() => setTyped(value)}
          onChange={(event) => {
            const text = `#${event.target.value.replace(/[^0-9a-f]/gi, "").slice(0, 6)}`;
            setTyped(text);
            if (HEX.test(text)) save(text.toLowerCase());
          }} />
        {slot.key === "sourceColor" ? null : automatic
          ? <span className="row-hint">{t.colourAutoHint}</span>
          : <button type="button" className="tonal-button" onClick={() => save("")}>{t.colourAuto}</button>}
      </div>
    </div>
  );
}
