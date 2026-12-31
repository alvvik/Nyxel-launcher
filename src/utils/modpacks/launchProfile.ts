import { invoke } from "@tauri-apps/api/core";

export function launchProfile(id: string): Promise<void> {
  return invoke("launch_profile", { id });
}
