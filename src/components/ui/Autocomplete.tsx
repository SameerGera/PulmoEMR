import { useEffect, useRef, useState, type ReactNode } from "react";

type Props<T> = {
  query: string;
  onQueryChange: (value: string) => void;
  items: T[];
  itemKey: (item: T) => string;
  onSelect: (item: T) => void;
  renderItem: (item: T) => ReactNode;
  placeholder: string;
  ariaLabel: string;
};

export function Autocomplete<T>({
  query,
  onQueryChange,
  items,
  itemKey,
  onSelect,
  renderItem,
  placeholder,
  ariaLabel,
}: Props<T>) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    setActive(0);
  }, [query, items.length]);

  function choose(item: T | undefined) {
    if (!item) {
      return;
    }
    onSelect(item);
    setOpen(false);
  }

  return (
    <div className="relative">
      <input
        ref={inputRef}
        value={query}
        placeholder={placeholder}
        aria-label={ariaLabel}
        aria-expanded={open}
        className="h-8 w-full rounded-md border border-slate-300 bg-white px-2 text-sm text-slate-900 transition-colors duration-150 outline-none focus-visible:border-teal-600"
        onChange={(event) => {
          onQueryChange(event.target.value);
          setOpen(true);
        }}
        onFocus={() => setOpen(true)}
        onKeyDown={(event) => {
          if (event.key === "ArrowDown") {
            event.preventDefault();
            setOpen(true);
            setActive((index) => Math.min(index + 1, Math.max(items.length - 1, 0)));
          } else if (event.key === "ArrowUp") {
            event.preventDefault();
            setActive((index) => Math.max(index - 1, 0));
          } else if (event.key === "Enter" && open) {
            event.preventDefault();
            event.stopPropagation();
            choose(items[active]);
          } else if (event.key === "Tab" && open && items[active]) {
            choose(items[active]);
          } else if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            setOpen(false);
          }
        }}
      />
      {open && items.length > 0 ? (
        <ul className="absolute z-20 mt-1 max-h-64 w-full overflow-auto rounded-md border border-slate-200 bg-white shadow-lg duration-150 animate-in fade-in-0 zoom-in-95" role="listbox">
          {items.map((item, index) => (
            <li key={itemKey(item)}>
              <button
                type="button"
                className={`block w-full px-2 py-1 text-left text-sm ${index === active ? "bg-teal-50" : "bg-white"}`}
                onMouseDown={(event) => event.preventDefault()}
                onMouseEnter={() => setActive(index)}
                onClick={() => choose(item)}
              >
                {renderItem(item)}
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}
