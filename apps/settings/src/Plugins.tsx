import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Card } from "./controls";
import type { Texts } from "./i18n";

/** Mirrors `argentwin_shell::plugins::Plugin`. */
export interface Plugin {
  id: string; name: string; description: string; github: boolean;
  version: string; latest: string; path: string;
}

/** Repositories offered until they are added. */
const SUGGESTED = [{ id: "NobodyNot543/WinRaptor", name: "WinRaptor" }];

/** Programs from GitHub or the computer, opened from here or the launcher. */
export function Plugins({ t }: { t: Texts }) {
  const [plugins, setPlugins] = useState<Plugin[]>([]);
  const [repository, setRepository] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [asking, setAsking] = useState<string | null>(null);

  const reload = () => invoke<Plugin[] | null>("list_plugins").then((list) => setPlugins(list ?? []));
  useEffect(() => {
    reload()
      .then(() => invoke<Plugin[] | null>("refresh_plugins"))
      .then((list) => { if (list) setPlugins(list); })
      .catch(() => {});
  }, []);

  const words: Record<string, string> = {
    bad_repository: t.pluginErrorRepository, not_found: t.pluginErrorNotFound,
    no_release: t.pluginErrorNoRelease, no_program: t.pluginErrorNoProgram,
    bad_download: t.pluginErrorDownload, in_use: t.pluginErrorInUse,
    not_installed: t.pluginErrorNotInstalled, not_a_program: t.pluginErrorNoProgram,
  };
  const run = async (key: string, action: () => Promise<unknown>) => {
    setBusy(key);
    setError(null);
    try {
      await action();
    } catch (reason) {
      setError(words[String(reason)] ?? String(reason));
    } finally {
      await reload().catch(() => {});
      setBusy(null);
    }
  };
  const add = (id: string) => run("add", async () => {
    await invoke("add_plugin_repository", { repository: id });
    setRepository("");
  });

  const known = (id: string) => plugins.some((p) => p.id.toLowerCase() === id.toLowerCase());
  const suggested = SUGGESTED.filter((s) => !known(s.id));

  return <>
    <Card id="plugins-add" title={t.pluginsAdd}>
      <div className="plugins-add">
        <p className="google-fonts-hint">{t.pluginsHint}</p>
        <form onSubmit={(event) => { event.preventDefault(); void add(repository); }}>
          <input className="text-input" value={repository} placeholder="https://github.com/…"
            aria-label={t.pluginsRepository} spellCheck={false}
            onChange={(event) => setRepository(event.target.value)} />
          <button type="submit" className="tonal-button" disabled={busy !== null || repository.trim() === ""}>
            {busy === "add" ? t.pluginsWorking : t.pluginsAddButton}
          </button>
          <button type="button" className="tonal-button" disabled={busy !== null}
            onClick={() => { void run("program", () => invoke("add_plugin_program", { filter: t.pluginsProgram })); }}>
            {t.pluginsProgram}
          </button>
        </form>
        {error ? <p className="google-fonts-error" role="alert">{error}</p> : null}
        {suggested.map((s) => <div key={s.id} className="plugin">
          <span className="plugin-mark" aria-hidden="true">{s.name.slice(0, 1)}</span>
          <span className="plugin-text"><strong>{s.name}</strong><small>{t.pluginsSuggested} · {s.id}</small></span>
          <button type="button" className="tonal-button" disabled={busy !== null}
            onClick={() => { void add(s.id); }}>{t.pluginsAddButton}</button>
        </div>)}
      </div>
    </Card>
    <Card id="plugins-list" title={t.pluginsMine}>
      <div className="plugins-list">
        {plugins.length === 0 ? <p className="google-fonts-hint">{t.pluginsEmpty}</p> : null}
        {plugins.map((p) => {
          const installed = p.path !== "";
          const newer = p.github && installed && p.latest !== "" && p.latest !== p.version;
          return <div key={p.id} className="plugin">
            <span className="plugin-mark" aria-hidden="true">{p.name.slice(0, 1).toUpperCase()}</span>
            <span className="plugin-text">
              <strong>{p.name}{p.version ? <em>{p.version}</em> : null}</strong>
              <small title={p.id}>{p.description || p.id}</small>
            </span>
            <span className="plugin-actions">
              {asking === p.id ? <>
                <button type="button" className="text-button" disabled={busy !== null}
                  onClick={() => { setAsking(null); void run(p.id, () => invoke("remove_plugin", { id: p.id })); }}>
                  {t.pluginsRemoveSure}
                </button>
                <button type="button" className="tonal-button" onClick={() => setAsking(null)}>{t.pluginsKeep}</button>
              </> : <>
                {installed && !newer ? <button type="button" className="tonal-button" disabled={busy !== null}
                  onClick={() => { void run(p.id, () => invoke("open_plugin", { id: p.id })); }}>{t.pluginsOpen}</button> : null}
                {!installed || newer ? <button type="button" className="tonal-button" disabled={busy !== null}
                  onClick={() => { void run(p.id, () => invoke("install_plugin", { id: p.id })); }}>
                  {busy === p.id ? t.pluginsWorking : newer ? `${t.pluginsUpdate} ${p.latest}` : t.pluginsInstall}
                </button> : null}
                {p.github ? <button type="button" className="text-button plain"
                  onClick={() => { void invoke("open_plugin_page", { repository: p.id }); }}>GitHub</button> : null}
                <button type="button" className="text-button" disabled={busy !== null}
                  onClick={() => setAsking(p.id)}>{t.pluginsRemove}</button>
              </>}
            </span>
          </div>;
        })}
      </div>
    </Card>
    <p className="card-note">{t.pluginsSafety}</p>
  </>;
}
