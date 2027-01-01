"use client";

import { useEffect, useState } from "react";
import { Play, Plus, Settings, Square } from "lucide-react";

import { getModpacks, type Modpack } from "@/utils/modpacks/getModpacks";
import {
  killProfile,
  launchProfile,
  getActiveProfile,
} from "@/utils/modpacks/launchProfile";
import EditProfileModal from "@/components/profile/modal";

export default function Home() {
  const [modPacks, setModPacks] = useState<Modpack[]>([]);
  const [loading, setLoading] = useState(true);
  const [launchingId, setLaunchingId] = useState<string | null>(null);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [killingId, setKillingId] = useState<string | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);

  const gameRunning = activeId !== null || killingId !== null;

  useEffect(() => {
    let cancelled = false;

    (async () => {
      try {
        const profiles = await getModpacks();
        if (!cancelled) setModPacks(profiles);
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    let checking = false;

    const refreshActiveProfile = async () => {
      if (checking) return;
      checking = true;

      try {
        const active = await getActiveProfile();
        if (!cancelled) setActiveId(active);
      } catch (err) {
        console.error("Failed to refresh active profile:", err);
      } finally {
        checking = false;
      }
    };

    void refreshActiveProfile();
    const interval = window.setInterval(() => {
      void refreshActiveProfile();
    }, 1000);

    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, []);

  const handleLaunch = async (id: string) => {
    setLaunchError(null);
    setLaunchingId(id);
    try {
      await launchProfile(id);
      setActiveId(id);
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setLaunchError(message);
    } finally {
      setLaunchingId(null);
    }
  };

  const handleKill = async (id: string) => {
    setLaunchError(null);
    setKillingId(id);
    try {
      await killProfile();
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setLaunchError(message);
    } finally {
      setKillingId(null);
    }
  };

  return (
    <div className="flex h-full flex-1 flex-col overflow-y-auto bg-background text-foreground">
      <div className="w-full px-10 py-10">
        <header className="mb-6 flex items-center justify-between border-b border-border pb-4">
          <div className="flex items-baseline gap-3">
            <h1 className="text-xl font-semibold tracking-tight">Instances</h1>
            <span className="text-xs text-muted tabular-nums">
              {loading ? "Loading..." : `${modPacks.length} profiles`}
            </span>
          </div>

          <button
            type="button"
            disabled={gameRunning}
            className={
              "inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border border-border bg-surface px-3 text-xs font-medium text-foreground transition hover:bg-background " +
              (gameRunning ? "opacity-50 cursor-not-allowed pointer-events-none" : "")
            }
          >
            <Plus className="h-3.5 w-3.5" />
            New profile
          </button>
        </header>

        {launchError && (
          <div className="mb-4 rounded-md border border-red-500/30 bg-surface px-3 py-2 text-xs text-red-400">
            {launchError}
          </div>
        )}

        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {modPacks.map((pack) => (
            <div
              key={pack.id}
              className="flex flex-col justify-between gap-4 rounded-lg border border-border bg-surface p-4"
            >
              <div>
                <h2 className="truncate text-sm font-medium">{pack.name}</h2>
                <p className="mt-0.5 text-xs text-muted">
                  {pack.version} &middot; {pack.loader} &middot; {pack.modCount}{" "}
                  {pack.modCount === 1 ? "mod" : "mods"}
                  {gameRunning && pack.id === activeId && (
                    <span className="ml-2 inline-flex items-center gap-1 px-2 py-0.5 rounded-full border border-accent bg-accent/10 text-[10px] text-accent font-medium">
                      Running
                    </span>
                  )}
                </p>
              </div>

              <div className="flex items-center justify-end gap-2">
                <EditProfileModal
                  pack={pack}
                  onSaved={(updated) => {
                    setModPacks((prev) =>
                      prev.map((p) => (p.id === updated.id ? updated : p)),
                    );
                  }}
                  trigger={
                    <button
                      className={
                        "inline-flex h-8 w-8 cursor-pointer items-center justify-center rounded-md border border-border text-muted transition hover:bg-background hover:text-foreground" +
                        (gameRunning ? " opacity-50 cursor-not-allowed pointer-events-none" : "")
                      }
                      disabled={gameRunning}
                    aria-disabled={gameRunning}
                  >
                      <Settings className="h-3.5 w-3.5" />
                    </button>
                  }
                />

                {pack.id === activeId ? (
                  <button
                    className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md bg-red-500 px-3 text-xs font-medium text-[#0d0c0b] transition hover:bg-red-600 disabled:opacity-50"
                    disabled={killingId === pack.id}
                    onClick={() => handleKill(pack.id)}
                  >
                    <Square className="h-3 w-3 fill-current" />
                    {killingId === pack.id ? "Killing..." : "Kill Game"}
                  </button>
                ) : (
                  <button
                    className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md bg-accent px-3 text-xs font-medium text-[#0d0c0b] transition hover:opacity-90 disabled:cursor-not-allowed disabled:opacity-50"
                    disabled={launchingId === pack.id || gameRunning}
                    onClick={() => handleLaunch(pack.id)}
                  >
                    <Play className="h-3 w-3 fill-current" />
                    {launchingId === pack.id ? "Launching..." : "Launch"}
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
