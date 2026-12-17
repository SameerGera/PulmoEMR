import { Separator as SeparatorPrimitive } from "@base-ui/react/separator";
import { cn } from "@/lib/utils";

function Separator({ className, ...props }: React.ComponentProps<typeof SeparatorPrimitive>) {
  return <SeparatorPrimitive data-slot="separator" className={cn("shrink-0 bg-slate-200 data-[orientation=horizontal]:h-px data-[orientation=horizontal]:w-full data-[orientation=vertical]:h-full data-[orientation=vertical]:w-px", className)} {...props} />;
}

export { Separator };
