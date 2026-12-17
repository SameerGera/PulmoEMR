import * as React from "react";
import { cn } from "@/lib/utils";

function Textarea({ className, ...props }: React.ComponentProps<"textarea">) {
  return (
    <textarea
      data-slot="textarea"
      className={cn(
        "w-full rounded-md border border-slate-300 bg-white px-2 py-1 text-sm text-slate-900 transition-colors duration-150 outline-none placeholder:text-slate-400 focus-visible:border-teal-600 disabled:bg-slate-100",
        className,
      )}
      {...props}
    />
  );
}

export { Textarea };
