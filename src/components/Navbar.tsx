"use client";
import { useRouter } from "next/navigation";
import { useNavContext } from "@/contexts/NavContext";

export function Navbar() {
  const router = useRouter();
  const { steps, currentStep } = useNavContext();

  return (
    <aside className="w-64 shrink-0 border-r border-base-300 p-6">
      <ul className="steps steps-vertical">
        {steps.map((step) => {
          const isCurrent = step.id === currentStep?.id;
          return (
            <li
              key={step.id}
              className={`step w-full text-left cursor-pointer  ${
                isCurrent ? "step-primary" : ""
              }`}
              onClick={() => router.push(step.path)}
            >
              {step.label}
            </li>
          );
        })}
      </ul>
    </aside>
  );
}
