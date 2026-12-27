"use client";

import { createContext, useContext, type ReactNode } from "react";
import { usePathname } from "next/navigation";
import { Cpu, Home } from "lucide-react";

export const navSteps = [
  { id: "welcome", label: <Home />, path: "/" },
  { id: "systemSetup", label: <Cpu />, path: "/systemsetup" },
] as const;

export type NavStepId = (typeof navSteps)[number]["id"];
export type NavStep = (typeof navSteps)[number];

type NavContextValue = {
  steps: typeof navSteps;
  currentStep: NavStep | undefined;
  currentIndex: number;
};

const NavContext = createContext<NavContextValue | null>(null);

export function NavContextProvider({
  children,
}: {
  children: ReactNode;
}) {
  const pathname = usePathname();
  const currentIndex = navSteps.findIndex((s) => s.path === pathname);
  const currentStep =
    currentIndex >= 0 ? navSteps[currentIndex] : undefined;

  return (
    <NavContext.Provider
      value={{ steps: navSteps, currentStep, currentIndex }}
    >
      {children}
    </NavContext.Provider>
  );
}

export function useNavContext() {
  const context = useContext(NavContext);
  if (!context) {
    throw new Error("useNavContext must be used within a NavContextProvider");
  }
  return context;
}
