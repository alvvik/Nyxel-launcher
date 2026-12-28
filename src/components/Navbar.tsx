"use client";
import { useRouter } from "next/navigation";

import { useNavContext } from "@/contexts/NavContext";
import { NavbarStepButton } from "./NavbarStepButton";

export function Navbar() {
  const router = useRouter();
  const { steps, currentStep } = useNavContext();

  return (
    <aside className="flex h-screen w-16 shrink-0 flex-col items-center justify-between border-r border-border bg-background/80 py-5">
      <div className="flex flex-col items-center gap-4">
        <NavbarStepButton onClick={() => router.push("/")}>
          {/*place for logo*/}Nyxel
        </NavbarStepButton>

        <nav className="flex flex-col items-center gap-2 rounded-full bg-surface p-1.5 ring-1 ring-border">
          {steps.map((step) => {
            const isCurrent = step.id === currentStep?.id;

            return (
              <NavbarStepButton
                key={step.id}
                className={
                  isCurrent
                    ? "bg-surface-hover text-accent ring-border hover:bg-surface-hover hover:text-accent"
                    : ""
                }
                onClick={() => router.push(step.path)}
              >
                {step.label}
              </NavbarStepButton>
            );
          })}
        </nav>
      </div>
    </aside>
  );
}
