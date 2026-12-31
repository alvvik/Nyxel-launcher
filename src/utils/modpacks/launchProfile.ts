import { invoke } from "@tauri-apps/api/core";

export function launchProfile(id: string): Promise<void> {
  let offline = false;
  let nick = "";

  try {
    offline = localStorage.getItem("nyxel:offlineMode") === "true";
    nick = localStorage.getItem("nyxel:offlineNick") ?? "Player";
  } catch {
    // If localStorage isn't available (shouldn't happen in Tauri UI), default to online mode.
    offline = false;
    nick = "Player";
  }

  return invoke("launch_profile", { id, offline, nick });
}
