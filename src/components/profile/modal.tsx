"use client";

import { useState, type FormEvent, type ReactElement } from "react";
import { Dialog } from "radix-ui";
import { X } from "lucide-react";

import type { Modpack } from "@/utils/modpacks/getModpacks";
import { updateProfile } from "@/utils/modpacks/updateProfile";

interface EditProfileModalProps {
  pack: Modpack;
  trigger: ReactElement;
  onSaved?: (updated: Modpack) => void;
}

const input =
  "w-full rounded-md border border-border bg-background px-3 py-2 text-xs text-foreground focus:border-accent focus:outline-none";

export default function EditProfileModal({
  pack,
  trigger,
  onSaved,
}: EditProfileModalProps) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState(pack.name);
  const [loader, setLoader] = useState(pack.loader);
  const [version, setVersion] = useState(pack.version);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  function onOpenChange(next: boolean) {
    setOpen(next);
    if (next) {
      setName(pack.name);
      setLoader(pack.loader);
      setVersion(pack.version);
      setError("");
    }
  }

  async function onSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    setSaving(true);
    setError("");

    try {
      const updated = await updateProfile({
        id: pack.id,
        name,
        loader,
        version,
      });
      setOpen(false);
      onSaved?.(updated);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Trigger asChild>{trigger}</Dialog.Trigger>
      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-50 bg-black" />
        <Dialog.Content className="fixed left-1/2 top-1/2 z-50 w-2/3 max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-surface p-5 text-foreground focus:outline-none">
          <div className="mb-4 flex items-center justify-between">
            <Dialog.Title className="text-sm font-semibold">
              Edit profile
            </Dialog.Title>
            <Dialog.Close asChild>
              <button className="cursor-pointer rounded-md p-1 text-muted hover:bg-background hover:text-foreground">
                <X className="size-4" />
              </button>
            </Dialog.Close>
          </div>

          <form onSubmit={onSubmit} className="space-y-3">
            <label className="block space-y-1">
              <span className="text-xs text-muted">Name</span>
              <input
                value={name}
                onChange={(e) => setName(e.target.value)}
                className={input}
              />
            </label>

            <label className="block space-y-1">
              <span className="text-xs text-muted">Loader</span>
              <input
                value={loader}
                onChange={(e) => setLoader(e.target.value)}
                className={input}
              />
            </label>

            <label className="block space-y-1">
              <span className="text-xs text-muted">Version</span>
              <input
                value={version}
                onChange={(e) => setVersion(e.target.value)}
                className={input}
              />
            </label>

            {error && <p className="text-xs text-red-400">{error}</p>}

            <div className="mt-5 flex justify-end gap-2">
              <Dialog.Close asChild>
                <button className="cursor-pointer rounded-md border border-border px-3 py-1.5 text-xs hover:bg-surface">
                  Cancel
                </button>
              </Dialog.Close>
              <button
                type="submit"
                disabled={saving}
                className="cursor-pointer rounded-md bg-accent px-3 py-1.5 text-xs font-medium hover:opacity-90 disabled:opacity-50"
              >
                {saving ? "Saving..." : "Save"}
              </button>
            </div>
          </form>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
