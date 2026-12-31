export interface Modpack {
  id: string;
  name: string;
  version: string;
  loader: string;
  modCount: number;
}

const modPacks: Modpack[] = [
  {
    id: "default",
    name: "Default",
    version: "26.4",
    loader: "Fabric",
    modCount: 18,
  },
  {
    id: "vanilla",
    name: "Vanilla",
    version: "26.4",
    loader: "Vanilla",
    modCount: 0,
  },
  {
    id: "fps-boost",
    name: "FPS Boost",
    version: "26.4.1",
    loader: "Fabric",
    modCount: 1,
  },
];

export async function getModpacks(): Promise<Modpack[]> {
  try {
    // When running inside Tauri, fetch real profiles from filesystem.
    const { invoke } = await import("@tauri-apps/api/core");
    return await invoke<Modpack[]>("list_profiles");
  } catch {
    // Fallback for non-Tauri environments (e.g. Next dev server).
    return modPacks;
  }
}
