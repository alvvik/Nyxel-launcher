"use client";

import { useEffect, useRef, useState } from "react";

import { getLauncherDefaults, updateLauncherMemory } from "@/utils/settings";

const RAM_MIN_MB = 1024;
const RAM_MAX_MB = 16384;
const RAM_STEP_MB = 256;
const RAM_DEBOUNCE_MS = 450;

const INPUT_CLASS =
  "w-full select-text rounded-lg border border-border bg-surface px-3 py-2 text-xs text-foreground placeholder:text-muted focus:border-accent focus:outline-none";

export default function Home() {
  const [minRamMb, setMinRamMb] = useState(2048);
  const [maxRamMb, setMaxRamMb] = useState(4096);
  const [jvmFlags, setJvmFlags] = useState("");
  const [dataDir, setDataDir] = useState("~/Nyxel-launcher");
  const [developerMode, setDeveloperMode] = useState(false);
  const [offlineMode, setOfflineMode] = useState(false);
  const [offlineNick, setOfflineNick] = useState("Player");
  const [customJavaBin, setCustomJavaBin] = useState("");

  const ramDebounceRef = useRef<number | null>(null);
  const hydratedRef = useRef(false);

  const scheduleRamUpdate = (nextMin: number, nextMax: number) => {
    setMinRamMb(nextMin);
    setMaxRamMb(nextMax);

    if (ramDebounceRef.current !== null) {
      window.clearTimeout(ramDebounceRef.current);
    }

    ramDebounceRef.current = window.setTimeout(() => {
      updateLauncherMemory(nextMin, nextMax).catch((err) => {
        console.error("Failed to update launcher memory:", err);
      });
    }, RAM_DEBOUNCE_MS);
  };

  useEffect(() => {
    let cancelled = false;
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setDeveloperMode(localStorage.getItem("nyxel:developerMode") === "true");
    setOfflineMode(localStorage.getItem("nyxel:offlineMode") === "true");
    setOfflineNick(localStorage.getItem("nyxel:offlineNick") ?? "Player");
    hydratedRef.current = true;

    getLauncherDefaults()
      .then(({ xmsMb, ramMb }) => {
        if (cancelled) return;
        setMinRamMb(Math.min(xmsMb, ramMb));
        setMaxRamMb(Math.max(xmsMb, ramMb));
      })
      .catch(() => {});

    return () => {
      cancelled = true;
      if (ramDebounceRef.current !== null) {
        window.clearTimeout(ramDebounceRef.current);
      }
    };
  }, []);

  useEffect(() => {
    if (!hydratedRef.current) return;
    localStorage.setItem("nyxel:developerMode", String(developerMode));
    localStorage.setItem("nyxel:offlineMode", String(offlineMode));
    localStorage.setItem("nyxel:offlineNick", offlineNick);
  }, [developerMode, offlineMode, offlineNick]);

  return (
    <div className="flex h-full flex-1 flex-col overflow-y-auto bg-background text-foreground">
      <div className="w-full px-10 py-10">
        <header className="border-b border-border pb-6">
          <h1 className="text-2xl font-bold tracking-tight">Settings</h1>
          <p className="mt-1 text-sm text-muted">
            Configure JVM memory, data directory, and core file verification.
          </p>
        </header>

        <section className="divide-y divide-border/60">
          <div className="grid gap-4 py-6 sm:grid-cols-[1fr_minmax(280px,420px)] sm:items-center">
            <div>
              <h2 className="text-sm font-medium">Initial memory (Xms)</h2>
              <p className="text-xs text-muted">
                Minimum RAM reserved when the game starts.
              </p>
            </div>
            <div className="flex items-center gap-3">
              <input
                type="range"
                min={RAM_MIN_MB}
                max={RAM_MAX_MB}
                step={RAM_STEP_MB}
                value={minRamMb}
                onChange={(e) => {
                  const nextMin = Number(e.target.value);
                  scheduleRamUpdate(nextMin, Math.max(nextMin, maxRamMb));
                }}
                className="w-full accent-accent"
              />
              <span className="w-16 text-right text-xs tabular-nums text-foreground">
                {minRamMb} MB
              </span>
            </div>
          </div>

          <div className="grid gap-4 py-6 sm:grid-cols-[1fr_minmax(280px,420px)] sm:items-center">
            <div>
              <h2 className="text-sm font-medium">Maximum memory (Xmx)</h2>
              <p className="text-xs text-muted">
                Upper RAM limit for the Minecraft process.
              </p>
            </div>
            <div className="flex items-center gap-3">
              <input
                type="range"
                min={RAM_MIN_MB}
                max={RAM_MAX_MB}
                step={RAM_STEP_MB}
                value={maxRamMb}
                onChange={(e) => {
                  const nextMax = Number(e.target.value);
                  scheduleRamUpdate(Math.min(nextMax, minRamMb), nextMax);
                }}
                className="w-full accent-accent"
              />
              <span className="w-16 text-right text-xs tabular-nums text-foreground">
                {maxRamMb} MB
              </span>
            </div>
          </div>

          <div className="grid gap-4 py-6 sm:grid-cols-[1fr_minmax(320px,560px)] sm:items-start">
            <div>
              <h2 className="text-sm font-medium">JVM flags</h2>
              <p className="text-xs text-muted">
                Extra arguments passed to the Java process.
              </p>
            </div>
            <textarea
              rows={3}
              spellCheck={false}
              className={INPUT_CLASS}
              value={jvmFlags}
              onChange={(e) => setJvmFlags(e.target.value)}
            />
          </div>

          <div className="grid gap-4 py-6 sm:grid-cols-[1fr_minmax(320px,560px)] sm:items-center">
            <div>
              <h2 className="text-sm font-medium">Data directory</h2>
              <p className="text-xs text-muted">
                Location for instances, assets, and logs.
              </p>
            </div>
            <input
              spellCheck={false}
              className={INPUT_CLASS}
              value={dataDir}
              onChange={(e) => setDataDir(e.target.value)}
            />
          </div>

          <div className="grid gap-4 py-6 sm:grid-cols-[1fr_auto] sm:items-center">
            <div>
              <h2 className="text-sm font-medium">File integrity (SHA-256)</h2>
              <p className="text-xs text-muted">
                Compares local core files against the server manifest.
              </p>
            </div>
            <button
              type="button"
              disabled
              className="rounded-lg border border-border bg-surface px-4 py-2 text-xs font-medium text-foreground transition hover:bg-surface-hover disabled:cursor-not-allowed"
            >
              Verify files
            </button>
          </div>

          <div className="grid gap-4 py-6 sm:grid-cols-[1fr_auto] sm:items-center">
            <div>
              <h2 className="text-sm font-medium">Developer mode</h2>
              <p className="text-xs text-muted">
                Enables extra debug controls.
              </p>
            </div>
            <button
              type="button"
              className="rounded-lg border border-border bg-red-500 px-4 py-2 text-xs font-medium text-foreground transition hover:bg-red-600"
              onClick={() => setDeveloperMode((prev) => !prev)}
            >
              {developerMode ? "Disable" : "Enable"}
            </button>
          </div>

          {developerMode && (
            <div className="divide-y divide-border/60">
              <div className="grid gap-4 py-6 sm:grid-cols-[1fr_auto] sm:items-center">
                <div>
                  <h2 className="text-sm font-medium">Offline mode</h2>
                  <p className="text-xs text-muted">
                    Skip online authentication.
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => setOfflineMode((prev) => !prev)}
                  className={
                    "relative inline-flex h-6 w-11 shrink-0 cursor-pointer items-center rounded-full border transition-colors focus:outline-none " +
                    (offlineMode
                      ? "border-accent bg-accent"
                      : "border-border bg-surface")
                  }
                >
                  <span
                    className={
                      "inline-block h-4 w-4 rounded-full bg-foreground transition-transform " +
                      (offlineMode ? "translate-x-6" : "translate-x-1")
                    }
                  />
                </button>
              </div>

              {offlineMode && (
                <div className="grid gap-4 py-6 sm:grid-cols-[1fr_minmax(320px,560px)] sm:items-center">
                  <div>
                    <h2 className="text-sm font-medium">Offline nick</h2>
                    <p className="text-xs text-muted">
                      Nick used in offline mode.
                    </p>
                  </div>
                  <input
                    spellCheck={false}
                    className={INPUT_CLASS}
                    value={offlineNick}
                    onChange={(e) => setOfflineNick(e.target.value)}
                    placeholder="Player"
                  />
                </div>
              )}

              <div className="grid gap-4 py-6 sm:grid-cols-[1fr_minmax(320px,560px)] sm:items-center">
                <div>
                  <h2 className="text-sm font-medium">Custom Java binary</h2>
                  <p className="text-xs text-muted">
                    Override detected Java path (experimental).
                  </p>
                </div>
                <input
                  disabled
                  spellCheck={false}
                  className={`${INPUT_CLASS} cursor-not-allowed`}
                  value={customJavaBin}
                  onChange={(e) => setCustomJavaBin(e.target.value)}
                  placeholder="/path/to/java"
                />
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
