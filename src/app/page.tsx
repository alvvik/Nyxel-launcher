"use client";

import * as Select from "@radix-ui/react-select";
import { Check, ChevronDown, Play, Square } from "lucide-react";
import Image from "next/image";
import { useEffect, useMemo, useState } from "react";

import fabricmc from "../../public/fabricmc.png";

import { getModpacks, type Modpack } from "@/utils/modpacks/getModpacks";
import {
  getActiveProfile,
  killProfile,
  launchProfile,
} from "@/utils/modpacks/launchProfile";

export default function Home() {
  const [modPacks, setModPacks] = useState<Modpack[]>([]);
  const [loading, setLoading] = useState(true);
  const [selectedId, setSelectedId] = useState<string>("default");
  const [activeId, setActiveId] = useState<string | null>(null);

  const [launching, setLaunching] = useState(false);
  const [stopping, setStopping] = useState(false);
  const [launchError, setLaunchError] = useState<string | null>(null);

  const gameRunning = activeId !== null;

  useEffect(() => {
    let cancelled = false;

    (async () => {
      try {
        const profiles = await getModpacks();
        if (!cancelled) setModPacks(profiles);
      } catch (err) {
        // Fallback should usually be handled in `getModpacks()`, but keep it safe.
        console.error(err);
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

  const effectiveSelectedId = useMemo(() => {
    if (modPacks.some((p) => p.id === selectedId)) return selectedId;
    return modPacks[0]?.id;
  }, [modPacks, selectedId]);

  const activeProfile = useMemo(() => {
    if (!effectiveSelectedId) return undefined;
    return modPacks.find((p) => p.id === effectiveSelectedId);
  }, [modPacks, effectiveSelectedId]);

  const runningProfile = useMemo(
    () => modPacks.find((profile) => profile.id === activeId),
    [modPacks, activeId],
  );

  const showFabricIcon = (activeProfile?.loader ?? "")
    .toLowerCase()
    .includes("fabric");

  const handleStop = async () => {
    setLaunchError(null);
    setStopping(true);
    try {
      await killProfile();
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setLaunchError(message);
    } finally {
      setStopping(false);
    }
  };

  return (
    <div className="relative flex h-full flex-1 flex-col justify-center overflow-hidden bg-background text-foreground">
      <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_72%_42%,rgba(229,154,60,0.16),transparent_48%),linear-gradient(90deg,rgba(13,12,11,0.95)_0%,rgba(13,12,11,0.72)_48%,rgba(13,12,11,0.88)_100%)]" />

      <div className="relative z-10 flex max-w-2xl flex-col items-start px-12">
        <h1 className="text-6xl font-black uppercase tracking-tight text-foreground">
          {activeProfile?.name ?? (loading ? "Loading..." : "No profiles")}
        </h1>
        <h2 className="mt-4 text-lg font-semibold text-muted">
          {activeProfile ? (
            <>
              {activeProfile.version} with {activeProfile.loader}{" "}
              {showFabricIcon && (
                <Image
                  src={fabricmc}
                  alt="fabricmc"
                  className="inline size-5"
                />
              )}
            </>
          ) : (
            <>Loading...</>
          )}
        </h2>

        <div className="mt-7 flex flex-wrap items-center gap-3">
          {launchError && (
            <div className="mb-5 w-full rounded-md border border-red-500/30 bg-surface px-4 py-2 text-sm text-red-400">
              {launchError}
            </div>
          )}

          <button
            type="button"
            disabled={
              gameRunning
                ? stopping
                : launching || loading || modPacks.length === 0
            }
            className={`flex h-12 items-center gap-3 rounded-xl px-8 text-sm font-extrabold uppercase tracking-wider shadow-md transition hover:scale-105 active:scale-95 disabled:cursor-not-allowed disabled:opacity-50 ${
              gameRunning
                ? "bg-red-500  hover:bg-red-600"
                : "bg-accent shadow-accent/30 hover:shadow-lg hover:shadow-accent/50"
            }`}
            onClick={
              gameRunning
                ? handleStop
                : async () => {
                    if (!effectiveSelectedId) return;

                    setLaunchError(null);
                    setLaunching(true);
                    try {
                      await launchProfile(effectiveSelectedId);
                    } catch (err) {
                      const message =
                        err instanceof Error ? err.message : String(err);
                      setLaunchError(message);
                      console.error(err);
                    } finally {
                      setLaunching(false);
                    }
                  }
            }
          >
            {gameRunning ? (
              <Square className="h-4 w-4 fill-current" />
            ) : (
              <Play className="h-4 w-4 fill-current" />
            )}
            <span>
              {gameRunning
                ? stopping
                  ? "Killing..."
                  : `Kill ${runningProfile?.name ?? "game"}`
                : launching
                  ? "Launching..."
                  : "Launch Game"}
            </span>
          </button>

          <Select.Root
            value={effectiveSelectedId ?? selectedId}
            onValueChange={setSelectedId}
          >
            <Select.Trigger
              disabled={loading || modPacks.length === 0 || gameRunning}
              className="flex h-12 min-w-48 items-center justify-between gap-3 rounded-xl border border-border bg-surface/90 px-4 text-sm font-semibold text-foreground backdrop-blur transition hover:border-accent/60 focus:border-accent focus:outline-none disabled:cursor-not-allowed disabled:opacity-50"
              aria-disabled={loading || modPacks.length === 0 || gameRunning}

            >
              <Select.Value placeholder="Choose profile" />
              <Select.Icon>
                <ChevronDown className="h-4 w-4 text-muted" />
              </Select.Icon>
            </Select.Trigger>

            <Select.Portal>
              <Select.Content
                position="popper"
                sideOffset={8}
                className="z-50 min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-xl border border-border bg-surface p-1 text-foreground shadow-xl"
              >
                <Select.Viewport>
                  {modPacks.map((profile) => (
                    <Select.Item
                      key={profile.id}
                      value={profile.id}
                      className="flex cursor-pointer items-center justify-between rounded-lg px-3 py-2 text-sm outline-none transition data-[highlighted]:bg-accent/20 data-[highlighted]:text-foreground"
                    >
                      <div className="flex flex-col text-left">
                        <Select.ItemText>{profile.name}</Select.ItemText>
                        <span className="text-[11px] text-muted">
                          {profile.version} · {profile.loader}
                        </span>
                      </div>
                      <Select.ItemIndicator>
                        <Check className="h-4 w-4 text-accent" />
                      </Select.ItemIndicator>
                    </Select.Item>
                  ))}
                </Select.Viewport>
              </Select.Content>
            </Select.Portal>
          </Select.Root>
        </div>
      </div>
    </div>
  );
}
