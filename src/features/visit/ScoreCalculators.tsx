import { Button } from "@/components/ui/button";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { useState } from "react";

const MMRC = [
  "0 — breathless only on strenuous exercise",
  "1 — short of breath hurrying or on a slight hill",
  "2 — walks slower than peers, or stops for breath",
  "3 — stops for breath after about 100 m",
  "4 — too breathless to leave the house",
];

const ACT = [
  "In the past 4 weeks, how much of the time did asthma keep you from work or school?",
  "How often did you have shortness of breath?",
  "How often did symptoms wake you at night?",
  "How often did you use a rescue inhaler?",
  "How would you rate your asthma control?",
];

const CAT = [
  "Cough",
  "Phlegm",
  "Chest tightness",
  "Breathlessness on hills or stairs",
  "Activity limitation at home",
  "Confidence leaving home",
  "Sleep",
  "Energy",
];

export function ScoreCalculators({
  disabled,
  onMmrc,
  onAct,
  onCat,
}: {
  disabled: boolean;
  onMmrc: (grade: number) => void;
  onAct: (score: number) => void;
  onCat: (score: number) => void;
}) {
  const [act, setAct] = useState<number[]>([3, 3, 3, 3, 3]);
  const [cat, setCat] = useState<number[]>(Array.from({ length: 8 }, () => 0));
  return (
    <div className="flex flex-wrap gap-1">
      <Popover>
        <PopoverTrigger disabled={disabled} className="rounded border border-slate-300 px-2 py-1 text-xs text-slate-700 transition-colors duration-150 hover:bg-slate-50">
          mMRC
        </PopoverTrigger>
        <PopoverContent className="w-96">
          {MMRC.map((label, grade) => (
            <button key={label} type="button" className="block w-full rounded px-1 py-1 text-left text-xs transition-colors duration-150 hover:bg-teal-50" onClick={() => onMmrc(grade)}>
              {label}
            </button>
          ))}
        </PopoverContent>
      </Popover>
      <Popover>
        <PopoverTrigger disabled={disabled} className="rounded border border-slate-300 px-2 py-1 text-xs text-slate-700 transition-colors duration-150 hover:bg-slate-50">
          ACT
        </PopoverTrigger>
        <PopoverContent className="w-96">
          {ACT.map((question, index) => (
            <label key={question} className="mb-1 block text-xs text-slate-600">
              {question}
              <input className="mt-1 w-full" type="range" min={1} max={5} value={act[index]} onChange={(event) => setAct(act.map((value, item) => (item === index ? Number(event.target.value) : value)))} />
            </label>
          ))}
          <Button type="button" size="sm" onClick={() => onAct(act.reduce((sum, value) => sum + value, 0))}>
            Use {act.reduce((sum, value) => sum + value, 0)}
          </Button>
        </PopoverContent>
      </Popover>
      <Popover>
        <PopoverTrigger disabled={disabled} className="rounded border border-slate-300 px-2 py-1 text-xs text-slate-700 transition-colors duration-150 hover:bg-slate-50">
          CAT
        </PopoverTrigger>
        <PopoverContent className="w-96">
          {CAT.map((question, index) => (
            <label key={question} className="mb-1 block text-xs text-slate-600">
              {question}
              <input className="mt-1 w-full" type="range" min={0} max={5} value={cat[index]} onChange={(event) => setCat(cat.map((value, item) => (item === index ? Number(event.target.value) : value)))} />
            </label>
          ))}
          <Button type="button" size="sm" onClick={() => onCat(cat.reduce((sum, value) => sum + value, 0))}>
            Use {cat.reduce((sum, value) => sum + value, 0)}
          </Button>
        </PopoverContent>
      </Popover>
    </div>
  );
}
