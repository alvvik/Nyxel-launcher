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
  try {
    return {
      id: input.id || "1",
      name: input.name || "Vanilla",
      version: input.version || "26.4.1",
      loader: input.loader || "Fabric",
      modCount: 12,
    };
  } catch {
    return { ...input, modCount: 0 };
  }
}
