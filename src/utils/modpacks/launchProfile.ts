import { invoke } from "@tauri-apps/api/core";

export function launchProfile(id: string): Promise<void> {
  let offline = false;
  let nick = "";

  try {
    offline = localStorage.getItem("nyxel:offlineMode") === "true";
    nick = localStorage.getItem("nyxel:offlineNick") ?? "Player";
  } catch {
    offline = false;
    nick = "Player";
  }

  return invoke("launch_profile", { id, offline, nick });
}

export function killProfile(): Promise<void> {
  return invoke("kill_profile");
}

export function getActiveProfile(): Promise<string | null> {
  return invoke("get_active_profile");
}
