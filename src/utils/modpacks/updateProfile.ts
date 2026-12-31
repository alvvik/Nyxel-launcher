import { invoke } from "@tauri-apps/api/core";
import type { Modpack } from "./getModpacks";

export type UpdateProfileInput = {
  id: string;
  name: string;
  loader: string;
  version: string;
};

export async function updateProfile(
  input: UpdateProfileInput,
): Promise<Modpack> {
  return await invoke<Modpack>("update_profile", input);
}
