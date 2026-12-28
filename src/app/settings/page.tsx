export default function Home() {
  return (
    <div className="relative flex h-full flex-1 flex-col justify-center overflow-hidden bg-background text-foreground">
      <div className="pointer-events-none absolute inset-0  bg-[radial-gradient(circle_at_72%_42%,rgba(229,154,60,0.16),transparent_48%),linear-gradient(90deg,rgba(13,12,11,0.95)_0%,rgba(13,12,11,0.72)_48%,rgba(13,12,11,0.88)_100%)]" />
      <div className="relative z-10 flex max-w-2xl flex-col items-start px-12"></div>
    </div>
  );
}
