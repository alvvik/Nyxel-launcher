"use client";

import type { ReactNode } from "react";

type Props = {
  children?: ReactNode;
  className?: string;
  onClick: () => void;
};
export function NavbarStepButton({ children, className, onClick }: Props) {
  return (
    <button
      onClick={onClick}
      className={`flex size-10 items-center justify-center rounded-full transition bg-surface text-muted ring-1 ring-border hover:bg-surface-hover/60 hover:text-foreground ${className ?? ""}`}
    >
      {children}
    </button>
  );
}
