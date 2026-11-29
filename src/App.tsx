import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { check } from "@tauri-apps/plugin-updater";
import {
  Activity,
  Clapperboard,
  Clock3,
  FolderOpen,
  Gamepad2,
  Settings,
  Shield,
  Video,
  CircleHelp,
  Download,
  RefreshCw,
} from "lucide-react";

type Page = "home" | "clips" | "settings";

type Status = {
  recording: boolean;
  game: string | null;
  window_title: string | null;
  replay_seconds: number;
};

export default function App() {
  const [page, setPage] = useState<Page>("home");
  const [status, setStatus] = useState<Status>({
    recording: false,
    game: null,
    window_title: null,
    replay_seconds: 60,
  });
  const [startup, setStartup] = useState(false);
  const [notice, setNotice] = useState("Clipify is ready");
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  useEffect(() => {
    invoke<Status>("get_status").then(setStatus).catch(() => {});
    const un = listen("clip-saved", () => setNotice("Clip saved"));
    const poll = window.setInterval(
      () => invoke<Status>("get_status").then(setStatus).catch(() => {}),
      2500
    );
    return () => {
      un.then((fn) => fn());
      window.clearInterval(poll);
    };
  }, []);

  // Auto-check for updates on launch
  useEffect(() => {
    const run = async () => {
      try {
        const update = await check();
        if (update) {
          setUpdateStatus(`Update available: v${update.version}`);
          setNotice(`Update available: v${update.version}`);
        }
      } catch {
        // Updater may not be configured yet (no pubkey / no release)
      }
    };
    run();
  }, []);

  const duration = (seconds: number) =>
    invoke("set_replay_duration", { seconds })
      .then(() => setStatus((s) => ({ ...s, replay_seconds: seconds })))
      .catch(() => setNotice("Open the desktop app to change settings"));

  const save = () =>
    invoke("save_clip")
      .then(() => setNotice("Replay save requested"))
      .catch(() => setNotice("Capture engine is not configured yet"));

  const checkForUpdates = async () => {
    setCheckingUpdate(true);
    setUpdateStatus("Checking…");
    try {
      const update = await check();
      if (update) {
        setUpdateStatus(`Update available: v${update.version}`);
        setNotice(`Update available: v${update.version}`);
        // Optionally: await update.downloadAndInstall();
      } else {
        setUpdateStatus("You're on the latest version");
        setNotice("You're on the latest version");
      }
    } catch (e) {
      setUpdateStatus("Could not check for updates");
      setNotice("Could not check for updates (no release yet?)");
    } finally {
      setCheckingUpdate(false);
    }
  };

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <div className="brandmark">
            <Clapperboard size={18} />
          </div>
          Clipify
        </div>
        <div className="label">WORKSPACE</div>
        <button
          className={page === "home" ? "nav active" : "nav"}
          onClick={() => setPage("home")}
        >
          <Activity /> Overview
        </button>
        <button
          className={page === "clips" ? "nav active" : "nav"}
          onClick={() => setPage("clips")}
        >
          <FolderOpen /> My clips
        </button>
        <div className="label gap">PREFERENCES</div>
        <button
          className={page === "settings" ? "nav active" : "nav"}
          onClick={() => setPage("settings")}
        >
          <Settings /> Settings
        </button>
        <div className="sidebottom">
          <div className="support">
            <CircleHelp size={16} /> Need help?
          </div>
          <div className="version">
            CLIPIFY <span>v0.1.0</span>
          </div>
        </div>
      </aside>

      <main className="main">
        <header className="top">
          <div>
            Clipify <span>/</span>{" "}
            {page === "home"
              ? "Overview"
              : page === "clips"
              ? "My clips"
              : "Settings"}
          </div>
          <div className="topright">
            <i /> All systems ready <b>C</b>
          </div>
        </header>

        {page === "home" && (
          <section className="content">
            <div className="welcome">
              <div>
                <div className="eyebrow">YOUR GAME MOMENTS, SAVED</div>
                <h1>Never miss the moment.</h1>
                <p>Capture the last seconds of gameplay with one key.</p>
              </div>
              <div className="welcomeicon">
                <Video size={28} />
              </div>
            </div>

            <div className="capture">
              <div className="capturehead">
                <div>
                  <div className="eyebrow">INSTANT REPLAY</div>
                  <h2>Replay buffer</h2>
                </div>
                <span className="ready">
                  <i /> Ready
                </span>
              </div>
              <div className="game">
                <div className="gameicon">
                  <Gamepad2 size={25} />
                </div>
                <div>
                  <strong>{status.game ?? "Waiting for a game"}</strong>
                  <p>
                    {status.window_title ??
                      "Open a game to see it detected here"}
                  </p>
                </div>
              </div>
              <div className="capturefoot">
                <div className="duration">
                  <Clock3 size={15} /> Replay length{" "}
                  <b>{status.replay_seconds}s</b>
                </div>
                <button className="primary" onClick={save}>
                  <Video size={16} /> Save replay <kbd>F8</kbd>
                </button>
              </div>
            </div>

            <div className="sectiontitle">
              <h2>Quick settings</h2>
              <span>Customize your capture</span>
            </div>
            <div className="quickgrid">
              <div className="quick">
                <div className="qicon">
                  <Clock3 />
                </div>
                <div>
                  <strong>Replay duration</strong>
                  <p>Choose how much gameplay to keep</p>
                </div>
                <select
                  value={status.replay_seconds}
                  onChange={(e) => duration(Number(e.target.value))}
                >
                  <option value="30">30 seconds</option>
                  <option value="60">60 seconds</option>
                  <option value="120">120 seconds</option>
                </select>
              </div>
              <div className="quick">
                <div className="qicon">
                  <Shield />
                </div>
                <div>
                  <strong>Game-only capture</strong>
                  <p>Ignore browsers and messaging apps</p>
                </div>
                <em>ON</em>
              </div>
            </div>
          </section>
        )}

        {page === "clips" && (
          <section className="content">
            <div className="eyebrow">YOUR LIBRARY</div>
            <h1>My clips</h1>
            <p className="muted">Your saved gameplay moments will appear here.</p>
            <div className="empty">
              <Clapperboard size={28} />
              <h3>No clips yet</h3>
              <p>Launch a supported game and press F8 to save a replay.</p>
            </div>
          </section>
        )}

        {page === "settings" && (
          <section className="content">
            <div className="eyebrow">PREFERENCES</div>
            <h1>Settings</h1>
            <p className="muted">Make Clipify work the way you want.</p>
            <div className="settings">
              <div className="setting">
                <div>
                  <strong>Launch on startup</strong>
                  <p>Open Clipify automatically when you sign in to Windows.</p>
                </div>
                <button
                  className={startup ? "toggle on" : "toggle"}
                  onClick={() => {
                    setStartup(!startup);
                    invoke("set_startup", { enabled: !startup }).catch(() =>
                      setNotice(
                        "Startup preference needs Windows installer wiring"
                      )
                    );
                  }}
                >
                  <span />
                </button>
              </div>
              <div className="setting">
                <div>
                  <strong>Save replay hotkey</strong>
                  <p>Save the last replay while playing a game.</p>
                </div>
                <kbd>F8</kbd>
              </div>
              <div className="setting">
                <div>
                  <strong>Replay duration</strong>
                  <p>How far back Clipify should keep available.</p>
                </div>
                <select
                  value={status.replay_seconds}
                  onChange={(e) => duration(Number(e.target.value))}
                >
                  <option value="30">30 seconds</option>
                  <option value="60">60 seconds</option>
                  <option value="120">120 seconds</option>
                </select>
              </div>
              <div className="setting">
                <div>
                  <strong>Auto updater</strong>
                  <p>
                    Checks GitHub Releases for new versions.
                    {updateStatus && (
                      <span style={{ display: "block", marginTop: 4 }}>
                        {updateStatus}
                      </span>
                    )}
                  </p>
                </div>
                <button
                  className="primary"
                  style={{ padding: "8px 14px", fontSize: 11 }}
                  onClick={checkForUpdates}
                  disabled={checkingUpdate}
                >
                  {checkingUpdate ? (
                    <RefreshCw size={14} className="spin" />
                  ) : (
                    <Download size={14} />
                  )}
                  {checkingUpdate ? " Checking…" : " Check for updates"}
                </button>
              </div>
            </div>
          </section>
        )}

        <footer>
          <span>
            <i /> {notice}
          </span>
          <span>Made for your best moments.</span>
        </footer>
      </main>
    </div>
  );
}
