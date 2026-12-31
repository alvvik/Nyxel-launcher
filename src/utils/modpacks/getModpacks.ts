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

export function getModpacks(): Modpack[] {
  /*call to rust to get profiles in files. Now returning hardcoded to show ui
   */
  return modPacks;
}
