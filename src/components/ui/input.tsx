import * as React from "react";
import { cn } from "@/lib/utils";

function Input({ className, ...props }: React.ComponentProps<"input">) {
  return (
    <input
      data-slot="input"
      className={cn(
        "h-8 w-full rounded-md border border-slate-300 bg-white px-2 text-sm text-slate-900 transition-colors duration-150 outline-none placeholder:text-slate-400 focus-visible:border-teal-600 disabled:bg-slate-100",
        className,
      )}
      {...props}
    />
  );
}

export { Input };
