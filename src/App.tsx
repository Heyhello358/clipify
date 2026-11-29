import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check } from "@tauri-apps/plugin-updater";
import {
  Activity, Clapperboard, Clock3, FolderOpen, Gamepad2, Settings, Shield,
  Video, Download, RefreshCw, Globe, MessageCircle, Link2, LogIn,
} from "lucide-react";

type Page = "home" | "clips" | "settings" | "minecraft";
type Status = {
  recording: boolean; game: string | null; window_title: string | null;
  process_name: string | null; replay_seconds: number; discord_user: string | null;
};
type ClipInfo = { id: string; name: string; path: string; created_at: string };

const SUPPORT_URL = "https://discord.gg/clipify";
const WEBSITE_URL = "https://github.com/Heyhello358/clipify";

export default function App() {
  const [page, setPage] = useState<Page>("home");
  const [status, setStatus] = useState<Status>({
    recording: false, game: null, window_title: null, process_name: null,
    replay_seconds: 30, discord_user: null,
  });
  const [startup, setStartup] = useState(false);
  const [notice, setNotice] = useState("Clipify is ready");
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [clips, setClips] = useState<ClipInfo[]>([]);
  const [mcServer, setMcServer] = useState("");
  const [mcApiKey, setMcApiKey] = useState("");
  const [mcPlayer, setMcPlayer] = useState("");
  const [mcCommand, setMcCommand] = useState("lp user {clipify_user} parent add vip");
  const [mcResult, setMcResult] = useState<string | null>(null);

  const refreshStatus = () => invoke<Status>("get_status").then(setStatus).catch(() => {});
  const refreshClips = () => invoke<ClipInfo[]>("list_clips").then(setClips).catch(() => {});

  useEffect(() => {
    refreshStatus();
    refreshClips();
    const u1 = listen<string>("clip-saved", (e) => { setNotice(`Clip saved: ${e.payload}`); refreshClips(); refreshStatus(); });
    const u2 = listen<string>("clip-status", (e) => setNotice(e.payload));
    const u3 = listen("clip-save-requested", () => { save(); });
    const poll = window.setInterval(refreshStatus, 2000);
    return () => { u1.then(f => f()); u2.then(f => f()); u3.then(f => f()); window.clearInterval(poll); };
  }, []);

  useEffect(() => {
    (async () => {
      try {
        const update = await check();
        if (update) setUpdateStatus(`Update available: v${update.version}`);
      } catch { /* no release */ }
    })();
  }, []);

  const duration = (seconds: number) =>
    invoke("set_replay_duration", { seconds })
      .then(() => setStatus(s => ({ ...s, replay_seconds: seconds })))
      .catch(e => setNotice(String(e)));

  const save = () => {
    setNotice("Starting capture…");
    invoke<string>("save_clip")
      .then(path => { setNotice(`Clip saved → ${path}`); refreshClips(); })
      .catch(e => setNotice(String(e)));
  };

  const checkForUpdates = async () => {
    setCheckingUpdate(true);
    setUpdateStatus("Checking…");
    try {
      const update = await check();
      if (update) { setUpdateStatus(`Update available: v${update.version}`); setNotice(`Update available: v${update.version}`); }
      else { setUpdateStatus("You're on the latest version"); setNotice("You're on the latest version"); }
    } catch {
      setUpdateStatus("Could not check for updates");
      setNotice("Could not check for updates (no release yet?)");
    } finally { setCheckingUpdate(false); }
  };

  const openSupport = () => invoke("open_url", { url: SUPPORT_URL }).catch(() => window.open(SUPPORT_URL, "_blank"));
  const openWebsite = () => invoke("open_url", { url: WEBSITE_URL }).catch(() => window.open(WEBSITE_URL, "_blank"));

  const discordLogin = async () => {
    const name = window.prompt("Discord display name (full OAuth needs a Discord App Client ID):");
    if (!name) return;
    await invoke("set_discord_user", { name });
    setStatus(s => ({ ...s, discord_user: name }));
    setNotice(`Logged in as ${name}`);
  };
  const discordLogout = async () => {
    await invoke("set_discord_user", { name: null });
    setStatus(s => ({ ...s, discord_user: null }));
    setNotice("Discord logged out");
  };

  const requestMcLink = async () => {
    setMcResult(null);
    try {
      const res = await invoke<string>("minecraft_request_link", {
        req: { server_id: mcServer || "default", api_key: mcApiKey, player_name: mcPlayer, command_template: mcCommand },
      });
      setMcResult(res);
      setNotice("Minecraft link recorded (one-time)");
    } catch (e) {
      setMcResult(String(e));
      setNotice(String(e));
    }
  };

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand"><div className="brandmark"><Clapperboard size={18} /></div>Clipify</div>
        <div className="label">WORKSPACE</div>
        <button className={page === "home" ? "nav active" : "nav"} onClick={() => setPage("home")}><Activity /> Overview</button>
        <button className={page === "clips" ? "nav active" : "nav"} onClick={() => { setPage("clips"); refreshClips(); }}><FolderOpen /> My clips</button>
        <button className={page === "minecraft" ? "nav active" : "nav"} onClick={() => setPage("minecraft")}><Link2 /> Minecraft</button>
        <div className="label gap">PREFERENCES</div>
        <button className={page === "settings" ? "nav active" : "nav"} onClick={() => setPage("settings")}><Settings /> Settings</button>
        <div className="sidebottom">
          <button className="nav" onClick={openSupport}><MessageCircle size={16} /> Support</button>
          <button className="nav" onClick={openWebsite}><Globe size={16} /> Website</button>
          <div className="version">CLIPIFY <span>v0.1.0</span></div>
        </div>
      </aside>
      <main className="main">
        <header className="top">
          <div>Clipify <span>/</span> {page === "home" ? "Overview" : page === "clips" ? "My clips" : page === "minecraft" ? "Minecraft" : "Settings"}</div>
          <div className="topright">
            {status.recording ? <><i style={{ background: "#ff4d4d" }} /> Recording…</> : <><i /> Ready</>}
            <b>{status.discord_user ? status.discord_user[0].toUpperCase() : "C"}</b>
          </div>
        </header>

        {page === "home" && (
          <section className="content">
            <div className="welcome">
              <div>
                <div className="eyebrow">YOUR GAME MOMENTS, SAVED</div>
                <h1>Never miss the moment.</h1>
                <p>Only game windows are recorded — browsers and messaging apps are blocked.</p>
              </div>
              <div className="welcomeicon"><Video size={28} /></div>
            </div>
            <div className="capture">
              <div className="capturehead">
                <div><div className="eyebrow">ACTIVE GAME</div><h2>What we are clipping</h2></div>
                <span className={status.game ? "ready" : "ready off"}><i /> {status.game ? "Game detected" : "No game focused"}</span>
              </div>
              <div className="game">
                <div className="gameicon"><Gamepad2 size={25} /></div>
                <div>
                  <strong>{status.game ?? "Waiting for a game"}</strong>
                  <p>{status.window_title ?? "Focus a game window (not Discord/Chrome/etc.)"}</p>
                </div>
              </div>
              <div className="capturefoot">
                <div className="duration"><Clock3 size={15} /> Length <b>{status.replay_seconds}s</b></div>
                <button className="primary" onClick={save} disabled={status.recording}>
                  <Video size={16} /> {status.recording ? "Recording…" : "Save clip"} <kbd>F8</kbd>
                </button>
              </div>
            </div>
            <div className="sectiontitle"><h2>Quick settings</h2><span>Capture options</span></div>
            <div className="quickgrid">
              <div className="quick">
                <div className="qicon"><Clock3 /></div>
                <div><strong>Clip duration</strong><p>How long to record on F8</p></div>
                <select value={status.replay_seconds} onChange={e => duration(Number(e.target.value))}>
                  <option value="15">15 seconds</option>
                  <option value="30">30 seconds</option>
                  <option value="60">60 seconds</option>
                  <option value="120">120 seconds</option>
                </select>
              </div>
              <div className="quick">
                <div className="qicon"><Shield /></div>
                <div><strong>Game-only capture</strong><p>Blocks browsers and messaging</p></div>
                <em>ON</em>
              </div>
            </div>
          </section>
        )}

        {page === "clips" && (
          <section className="content">
            <div className="eyebrow">YOUR LIBRARY</div>
            <h1>My clips</h1>
            <p className="muted">Saved to Documents/Clipify/clips</p>
            {clips.length === 0 ? (
              <div className="empty"><Clapperboard size={28} /><h3>No clips yet</h3><p>Focus a game and press F8 to record.</p></div>
            ) : (
              <div className="cliplist">
                {clips.map(c => (
                  <div className="cliprow" key={c.id}>
                    <Clapperboard size={18} />
                    <div><strong>{c.name}</strong><p>{c.created_at}</p></div>
                  </div>
                ))}
              </div>
            )}
          </section>
        )}

        {page === "minecraft" && (
          <section className="content">
            <div className="eyebrow">SERVER LINK</div>
            <h1>Minecraft</h1>
            <p className="muted">
              One-time link per Clipify account + Minecraft user + server.
              Owner sets console API key and a command template. Use <code>{"{clipify_user}"}</code> for the name.
            </p>
            <div className="settings" style={{ marginTop: 20 }}>
              <div className="field"><label>Server id</label>
                <input value={mcServer} onChange={e => setMcServer(e.target.value)} placeholder="my-smp" /></div>
              <div className="field"><label>Console API key</label>
                <input type="password" value={mcApiKey} onChange={e => setMcApiKey(e.target.value)} placeholder="from the server owner" /></div>
              <div className="field"><label>Your Minecraft name</label>
                <input value={mcPlayer} onChange={e => setMcPlayer(e.target.value)} placeholder="Steve" /></div>
              <div className="field"><label>Command template (owner)</label>
                <input value={mcCommand} onChange={e => setMcCommand(e.target.value)} placeholder="lp user {clipify_user} parent add vip" /></div>
              <button className="primary" onClick={requestMcLink}><Link2 size={14} /> Request one-time link</button>
              {mcResult && <pre className={'mcresult'}>{mcResult}</pre>}
            </div>
          </section>
        )}

        {page === "settings" && (
          <section className="content">
            <div className="eyebrow">PREFERENCES</div>
            <h1>Settings</h1>
            <div className="settings">
              <div className="setting">
                <div>
                  <strong>Discord</strong>
                  <p>{status.discord_user ? `Signed in as ${status.discord_user}` : "Not signed in — used for RPC and Minecraft links"}</p>
                </div>
                {status.discord_user
                  ? <button className="ghost" onClick={discordLogout}>Log out</button>
                  : <button className="primary" onClick={discordLogin}><LogIn size={14} /> Discord login</button>}
              </div>
              <div className="setting">
                <div>
                  <strong>Discord Rich Presence</strong>
                  <p>Shows Clipping [game] while recording (full RPC needs Discord Client ID later).</p>
                </div>
                <em>{status.recording ? "Active" : "Idle"}</em>
              </div>
              <div className="setting">
                <div><strong>Launch on startup</strong><p>Open Clipify when Windows starts.</p></div>
                <button className={startup ? "toggle on" : "toggle"} onClick={() => {
                  setStartup(!startup);
                  invoke("set_startup", { enabled: !startup }).catch(() => setNotice("Startup wiring needs installer"));
                }}><span /></button>
              </div>
              <div className="setting">
                <div><strong>Save clip hotkey</strong><p>Records the focused game window.</p></div>
                <kbd>F8</kbd>
              </div>
              <div className="setting">
                <div><strong>Clip duration</strong><p>Seconds to record on F8.</p></div>
                <select value={status.replay_seconds} onChange={e => duration(Number(e.target.value))}>
                  <option value="15">15s</option><option value="30">30s</option>
                  <option value="60">60s</option><option value="120">120s</option>
                </select>
              </div>
              <div className="setting">
                <div>
                  <strong>Auto updater</strong>
                  <p>Checks GitHub Releases.{updateStatus && <span style={{ display: "block", marginTop: 4 }}>{updateStatus}</span>}</p>
                </div>
                <button className="primary" style={{ padding: "8px 14px", fontSize: 11 }} onClick={checkForUpdates} disabled={checkingUpdate}>
                  {checkingUpdate ? <RefreshCw size={14} className="spin" /> : <Download size={14} />}
                  {checkingUpdate ? " Checking…" : " Check for updates"}
                </button>
              </div>
              <div className="setting">
                <div><strong>Support and website</strong><p>Get help or visit the site.</p></div>
                <div style={{ display: "flex", gap: 8 }}>
                  <button className="ghost" onClick={openSupport}>Support</button>
                  <button className="ghost" onClick={openWebsite}>Website</button>
                </div>
              </div>
            </div>
          </section>
        )}

        <footer>
          <span><i /> {notice}</span>
          <span>{status.game ? `Clipping: ${status.game}` : "Made for your best moments."}</span>
        </footer>
      </main>
    </div>
  );
}
