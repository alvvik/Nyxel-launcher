import { invoke } from "@tauri-apps/api/core";

export type LauncherDefaults = {
  profileId: string;
  version: string;
  nick: string;
  xmsMb: number;
  ramMb: number;
};

export async function getLauncherDefaults(): Promise<
  Pick<LauncherDefaults, "xmsMb" | "ramMb">
> {
  const defaults = await invoke<LauncherDefaults>("get_launcher_defaults");
  return { xmsMb: defaults.xmsMb, ramMb: defaults.ramMb };
}

export async function updateLauncherMemory(
  xmsMb: number,
  ramMb: number,
): Promise<void> {
  await invoke("update_launcher_memory", {
    xmsMb,
    ramMb,
  });
}
