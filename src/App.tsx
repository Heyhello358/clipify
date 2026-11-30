import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check } from "@tauri-apps/plugin-updater";
import {
  Activity, Clapperboard, Clock3, FolderOpen, Gamepad2, Settings, Shield,
  Video, Download, RefreshCw, Globe, MessageCircle, Link2, LogIn, Users, LogOut,
} from "lucide-react";

type Page = "home" | "clips" | "settings" | "minecraft" | "friends";
type Status = {
  recording: boolean; game: string | null; window_title: string | null;
  process_name: string | null; replay_seconds: number;
  discord_user: string | null; discord_avatar: string | null;
  discord_id: string | null; logged_in: boolean; is_owner: boolean;
};
type ClipInfo = { id: string; name: string; path: string; created_at: string };
type FriendSuggestion = {
  id: string; username: string; global_name: string | null;
  avatar: string | null; source: string;
};

const SUPPORT_URL = "https://discord.gg/clipify";
const WEBSITE_URL = "https://github.com/Heyhello358/clipify";

export default function App() {
  const [page, setPage] = useState<Page>("home");
  const [status, setStatus] = useState<Status | null>(null);
  const [booting, setBooting] = useState(true);
  const [loggingIn, setLoggingIn] = useState(false);
  const [startup, setStartup] = useState(false);
  const [notice, setNotice] = useState("Clipify is ready");
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [clips, setClips] = useState<ClipInfo[]>([]);
  const [friends, setFriends] = useState<FriendSuggestion[]>([]);
  const [friendsLoading, setFriendsLoading] = useState(false);
  const [mcServer, setMcServer] = useState("");
  const [mcApiKey, setMcApiKey] = useState("");
  const [mcPlayer, setMcPlayer] = useState("");
  const [mcCommand, setMcCommand] = useState("lp user {clipify_user} parent add vip");
  const [mcResult, setMcResult] = useState<string | null>(null);
  const [blocklist, setBlocklist] = useState<string[]>([]);
  const [blockInput, setBlockInput] = useState("");

  const refreshStatus = () =>
    invoke<Status>("get_status").then((s) => { setStatus(s); setBooting(false); }).catch(() => setBooting(false));
  const refreshClips = () => invoke<ClipInfo[]>("list_clips").then(setClips).catch(() => {});
  const loadBlocklist = () => { invoke<string[]>("get_blocklist").then(setBlocklist).catch(() => {}); };
  const loadFriends = () => {
    setFriendsLoading(true);
    invoke<FriendSuggestion[]>("discord_friend_suggestions")
      .then(setFriends).catch(() => setFriends([])).finally(() => setFriendsLoading(false));
  };

  useEffect(() => {
    refreshStatus();
    refreshClips();
    loadBlocklist();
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
      } catch { /* */ }
    })();
  }, []);

  const duration = (seconds: number) =>
    invoke("set_replay_duration", { seconds })
      .then(() => setStatus(s => s ? { ...s, replay_seconds: seconds } : s))
      .catch(e => setNotice(String(e)));

  const save = () => {
    if (!status?.logged_in) { setNotice("Log in with Discord first"); return; }
    setNotice("Starting capture…");
    invoke<string>("save_clip")
      .then(path => { setNotice(`Clip saved → ${path}`); refreshClips(); })
      .catch(e => setNotice(String(e)));
  };

  const doLogin = async () => {
    setLoggingIn(true);
    setNotice("Opening Discord…");
    try {
      const s = await invoke<Status>("discord_login");
      setStatus(s);
      setNotice(`Welcome, ${s.discord_user}`);
      loadFriends();
      loadBlocklist();
    } catch (e) {
      setNotice(String(e));
    } finally {
      setLoggingIn(false);
    }
  };

  const doLogout = async () => {
    await invoke("discord_logout");
    setStatus(s => s ? { ...s, logged_in: false, discord_user: null, discord_avatar: null, discord_id: null, is_owner: false } : s);
    setFriends([]);
    setNotice("Logged out");
  };

  const checkForUpdates = async () => {
    setCheckingUpdate(true);
    try {
      const update = await check();
      if (update) { setUpdateStatus(`Update available: v${update.version}`); setNotice(`Update available: v${update.version}`); }
      else { setUpdateStatus("You're on the latest version"); setNotice("You're on the latest version"); }
    } catch {
      setUpdateStatus("Could not check for updates");
      setNotice("Could not check for updates");
    } finally { setCheckingUpdate(false); }
  };

  const openSupport = () => invoke("open_url", { url: SUPPORT_URL }).catch(() => window.open(SUPPORT_URL, "_blank"));
  const openWebsite = () => invoke("open_url", { url: WEBSITE_URL }).catch(() => window.open(WEBSITE_URL, "_blank"));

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

  if (booting) {
    return (
      <div className="gate">
        <div className="gate-card">
          <div className="gate-logo"><Clapperboard size={28} /></div>
          <p className="gate-sub">Loading…</p>
        </div>
      </div>
    );
  }

  if (!status?.logged_in) {
    return (
      <div className="gate">
        <div className="gate-glow" />
        <div className="gate-card">
          <div className="gate-logo"><Clapperboard size={32} /></div>
          <h1>Clipify</h1>
          <p className="gate-sub">Sign in with Discord to clip your gameplay, link Minecraft, and find friends.</p>
          <button className="discord-btn" onClick={doLogin} disabled={loggingIn}>
            <LogIn size={18} />
            {loggingIn ? "Waiting for Discord…" : "Continue with Discord"}
          </button>
          <p className="gate-hint">Opens your browser. Keep Clipify open until you finish.</p>
        </div>
      </div>
    );
  }

  const s = status;

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brandmark"><Clapperboard size={18} /></div>
          <div>
            <div className="brand-name">Clipify</div>
            <div className="brand-tag">game clips</div>
          </div>
        </div>
        <div className="user-chip">
          {s.discord_avatar ? <img src={s.discord_avatar} alt="" className="avatar" /> : <div className="avatar fallback">{(s.discord_user || "C")[0]}</div>}
          <div className="user-meta">
            <strong>{s.discord_user}</strong>
            <span>{s.is_owner ? "Owner" : "Discord"}</span>
          </div>
        </div>
        <div className="label">WORKSPACE</div>
        <button className={page === "home" ? "nav active" : "nav"} onClick={() => setPage("home")}><Activity /> Overview</button>
        <button className={page === "clips" ? "nav active" : "nav"} onClick={() => { setPage("clips"); refreshClips(); }}><FolderOpen /> My clips</button>
        <button className={page === "friends" ? "nav active" : "nav"} onClick={() => { setPage("friends"); loadFriends(); }}><Users /> Friends</button>
        <button className={page === "minecraft" ? "nav active" : "nav"} onClick={() => setPage("minecraft")}><Link2 /> Minecraft</button>
        <div className="label gap">PREFERENCES</div>
        <button className={page === "settings" ? "nav active" : "nav"} onClick={() => { setPage("settings"); loadBlocklist(); }}><Settings /> Settings</button>
        <div className="sidebottom">
          <button className="nav" onClick={openSupport}><MessageCircle size={16} /> Support</button>
          <button className="nav" onClick={openWebsite}><Globe size={16} /> Website</button>
          <div className="version">CLIPIFY <span>v0.1.0</span></div>
        </div>
      </aside>
      <main className="main">
        <header className="top">
          <div className="crumb">Clipify <span>/</span> {page === "home" ? "Overview" : page === "clips" ? "My clips" : page === "friends" ? "Friends" : page === "minecraft" ? "Minecraft" : "Settings"}</div>
          <div className="topright">
            {s.recording ? <span className="pill rec">Recording</span> : <span className="pill ok">Ready</span>}
            {s.discord_avatar ? <img src={s.discord_avatar} alt="" className="top-avatar" /> : <b>{(s.discord_user || "C")[0]}</b>}
          </div>
        </header>

        {page === "home" && (
          <section className="content">
            <div className="welcome">
              <div>
                <div className="eyebrow">YOUR GAME MOMENTS</div>
                <h1>Never miss the moment.</h1>
                <p>Only game windows are recorded. Browsers and messaging apps are blocked.</p>
              </div>
              <div className="welcomeicon"><Video size={28} /></div>
            </div>
            <div className="capture">
              <div className="capturehead">
                <div><div className="eyebrow">ACTIVE GAME</div><h2>What we are clipping</h2></div>
                <span className={s.game ? "ready" : "ready off"}><i /> {s.game ? "Game detected" : "No game focused"}</span>
              </div>
              <div className="game">
                <div className="gameicon"><Gamepad2 size={25} /></div>
                <div>
                  <strong>{s.game ?? "Waiting for a game"}</strong>
                  <p>{s.window_title ?? "Focus a game window (not Discord or Chrome)"}</p>
                </div>
              </div>
              <div className="capturefoot">
                <div className="duration"><Clock3 size={15} /> Length <b>{s.replay_seconds}s</b></div>
                <button className="primary" onClick={save} disabled={s.recording}>
                  <Video size={16} /> {s.recording ? "Recording…" : "Save clip"} <kbd>F8</kbd>
                </button>
              </div>
            </div>
            <div className="sectiontitle"><h2>Quick settings</h2><span>Capture options</span></div>
            <div className="quickgrid">
              <div className="quick">
                <div className="qicon"><Clock3 /></div>
                <div><strong>Clip duration</strong><p>How long to record on F8</p></div>
                <select value={s.replay_seconds} onChange={e => duration(Number(e.target.value))}>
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
                    <div className="clip-thumb"><Clapperboard size={18} /></div>
                    <div><strong>{c.name}</strong><p>{c.created_at}</p></div>
                  </div>
                ))}
              </div>
            )}
          </section>
        )}

        {page === "friends" && (
          <section className="content">
            <div className="eyebrow">SOCIAL</div>
            <h1>Friends and servers</h1>
            <p className="muted">Suggestions from Discord. Full friends list needs Discord API approval; your servers always show.</p>
            <button className="ghost" style={{ marginBottom: 16 }} onClick={loadFriends} disabled={friendsLoading}>
              <RefreshCw size={14} className={friendsLoading ? "spin" : undefined} /> Refresh
            </button>
            {friendsLoading && friends.length === 0 ? (
              <p className="muted">Loading…</p>
            ) : friends.length === 0 ? (
              <div className="empty"><Users size={28} /><h3>No suggestions yet</h3><p>Join Discord servers or wait for friends API access.</p></div>
            ) : (
              <div className="friendgrid">
                {friends.map(f => (
                  <div className="friendcard" key={f.id + f.source}>
                    {f.avatar ? <img src={f.avatar} alt="" className="friend-av" /> : <div className="friend-av fallback">{f.username[0]}</div>}
                    <div>
                      <strong>{f.global_name && f.source === "friend" ? f.global_name : f.username}</strong>
                      <p>{f.source === "friend" ? "Discord friend" : "Your server"}</p>
                    </div>
                    <span className="tag">{f.source}</span>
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
            <p className="muted">One-time link per account. Use the clipify_user placeholder in the command.</p>
            <div className="panel">
              <div className="field"><label>Server id</label>
                <input value={mcServer} onChange={e => setMcServer(e.target.value)} placeholder="my-smp" /></div>
              <div className="field"><label>Console API key</label>
                <input type="password" value={mcApiKey} onChange={e => setMcApiKey(e.target.value)} placeholder="from the server owner" /></div>
              <div className="field"><label>Your Minecraft name</label>
                <input value={mcPlayer} onChange={e => setMcPlayer(e.target.value)} placeholder="Steve" /></div>
              <div className="field"><label>Command template (owner)</label>
                <input value={mcCommand} onChange={e => setMcCommand(e.target.value)} placeholder="lp user placeholder parent add vip" /></div>
              <button className="primary" onClick={requestMcLink}><Link2 size={14} /> Request one-time link</button>
              {mcResult && <pre className="mcresult">{mcResult}</pre>}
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
                  <p>Signed in as {s.discord_user}. Login is required to use Clipify.</p>
                </div>
                <button className="ghost" onClick={doLogout}><LogOut size={14} /> Log out</button>
              </div>
              <div className="setting">
                <div><strong>Discord Rich Presence</strong><p>Shows clipping status while recording.</p></div>
                <em>{s.recording ? "Active" : "Idle"}</em>
              </div>
              {s.is_owner && (
                <div className="setting" style={{ flexDirection: "column", alignItems: "stretch", gap: 12 }}>
                  <div>
                    <strong>Game restrictions (owner)</strong>
                    <p>Blocked process names. Only your Discord account can edit this list.</p>
                  </div>
                  <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                    {blocklist.map(p => (
                      <button key={p} className="ghost" style={{ fontSize: 10 }} onClick={() => {
                        const next = blocklist.filter(x => x !== p);
                        invoke<string[]>("set_blocklist", { processes: next }).then(setBlocklist).catch(e => setNotice(String(e)));
                      }} title="Remove">{p} ×</button>
                    ))}
                  </div>
                  <div style={{ display: "flex", gap: 8 }}>
                    <input value={blockInput} onChange={e => setBlockInput(e.target.value)} placeholder="process.exe" style={{ flex: 1, background: "#0e0e12", border: "1px solid #2a2a35", color: "#eee", borderRadius: 10, padding: "10px 12px", font: "12px Inter" }} />
                    <button className="primary" style={{ padding: "8px 14px" }} onClick={() => {
                      if (!blockInput.trim()) return;
                      const next = [...blocklist, blockInput.trim()];
                      invoke<string[]>("set_blocklist", { processes: next }).then(l => { setBlocklist(l); setBlockInput(""); }).catch(e => setNotice(String(e)));
                    }}>Add</button>
                    <button className="ghost" onClick={() => {
                      invoke<string[]>("reset_blocklist").then(setBlocklist).catch(e => setNotice(String(e)));
                    }}>Reset</button>
                  </div>
                </div>
              )}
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
                <select value={s.replay_seconds} onChange={e => duration(Number(e.target.value))}>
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
          <span>{s.game ? `Clipping: ${s.game}` : "Made for your best moments."}</span>
        </footer>
      </main>
    </div>
  );
}
