import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

interface Family {
  name: string;
  category: string;
  weights: number[];
  popularity: number;
}

export interface GoogleFontsTexts {
  googleFonts: string;
  googleFontsHint: string;
  googleFontsSearch: string;
  googleFontsInstall: string;
  googleFontsInstalling: string;
  googleFontsInstalled: string;
  googleFontsUse: string;
  googleFontsOffline: string;
}

/** Tells the font pickers to read the installed fonts again. */
export const FONTS_CHANGED = "argentwin-fonts-changed";

/** Search Google Fonts and install a family for this user, then use it. */
export function GoogleFonts({ t, onUse }: { t: GoogleFontsTexts; onUse: (family: string) => void }) {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<[Family, boolean][]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      invoke<[Family, boolean][]>("search_google_fonts", { query })
        .then((found) => { setResults(found); setError(null); })
        .catch(() => setError(t.googleFontsOffline));
    }, 250);
    return () => window.clearTimeout(timer);
  }, [query, t.googleFontsOffline]);

  const install = async (name: string) => {
    setBusy(name);
    try {
      await invoke<number>("install_google_font", { name });
      setResults((list) => list.map(([family, here]) => [family, here || family.name === name]));
      window.dispatchEvent(new Event(FONTS_CHANGED));
      setError(null);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setBusy(null);
    }
  };

  return <div className="google-fonts">
    <p className="google-fonts-hint">{t.googleFontsHint}</p>
    <input className="text-input wide" value={query} placeholder={t.googleFontsSearch}
      aria-label={t.googleFontsSearch} onChange={(event) => setQuery(event.target.value)} />
    {error ? <p className="google-fonts-error" role="alert">{error}</p> : null}
    <ul className="google-fonts-list">
      {results.map(([family, installed]) => <li key={family.name}>
        <span className="google-fonts-name">
          <strong>{family.name}</strong>
          <small>{family.category}</small>
        </span>
        {installed
          ? <button type="button" className="tonal-button" onClick={() => onUse(family.name)}>{t.googleFontsUse}</button>
          : <button type="button" className="tonal-button" disabled={busy !== null}
            onClick={() => { void install(family.name); }}>
            {busy === family.name ? t.googleFontsInstalling : t.googleFontsInstall}
          </button>}
        {installed ? <small className="google-fonts-done">{t.googleFontsInstalled}</small> : null}
      </li>)}
    </ul>
  </div>;
}
