import { HelpCircle } from "lucide-react";
import { GLOSSARY } from "../i18n";
import type { Language } from "../types";

interface GlossaryTipProps {
  term: keyof typeof GLOSSARY;
  lang: Language;
  label?: string;
}

export function GlossaryTip({ term, lang, label }: GlossaryTipProps) {
  const entry = GLOSSARY[term];
  const tip = entry ? entry[lang] : "";
  return (
    <span className="group relative inline-flex items-center gap-1 cursor-help border-b border-dotted border-slate-400/70">
      <span>{label ?? term}</span>
      <HelpCircle className="h-3.5 w-3.5 text-slate-400 group-hover:text-blue-500 transition-colors" />
      <span className="pointer-events-none absolute bottom-full left-1/2 z-50 mb-2 hidden w-64 -translate-x-1/2 rounded-lg border border-slate-700 bg-slate-900 px-3 py-2 text-xs font-normal leading-relaxed text-slate-100 shadow-xl group-hover:block">
        <strong className="text-sky-300">{term}:</strong> {tip}
      </span>
    </span>
  );
}
