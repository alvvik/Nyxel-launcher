import { Play } from "lucide-react";
import fabricmc from "../../public/fabricmc.png";
import Image from "next/image";
export default function Home() {
  return (
    <div className="relative flex h-full flex-1 flex-col justify-center overflow-hidden bg-background text-foreground">
      <div className="pointer-events-none absolute inset-0  bg-[radial-gradient(circle_at_72%_42%,rgba(229,154,60,0.16),transparent_48%),linear-gradient(90deg,rgba(13,12,11,0.95)_0%,rgba(13,12,11,0.72)_48%,rgba(13,12,11,0.88)_100%)]" />

      <div className="relative z-10 flex max-w-2xl flex-col items-start px-12">
        <h1 className="text-6xl font-black uppercase tracking-tight text-foreground">
          Default
        </h1>
        <h2 className="mt-4 text-lg font-semibold text-muted">
          26.4 with fabric{" "}
          <Image src={fabricmc} alt="fabricmc" className="inline size-5" />
        </h2>

        <div className="mt-7 flex items-center gap-3">
          <button className="flex h-12 items-center gap-3 rounded-xl bg-accent px-8 text-sm font-extrabold uppercase tracking-wider shadow-md shadow-accent/30 hover:shadow-lg hover:shadow-accent/50  hover:scale-105 active:scale-95 transition">
            <Play className="h-4 w-4 fill-current" />
            <span>Launch Game</span>
          </button>
        </div>
      </div>
    </div>
  );
}
