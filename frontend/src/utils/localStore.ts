import type { LedgerEntry, PlanItemInput, SavedPlan } from "../types";

const LEDGER_KEY = "mealwiki_local_ledger_v1";
const BUDGET_KEY = "mealwiki_local_monthly_budget_v1";
const DRAFT_KEY = "mealwiki_calc_draft_v1";
const PLANS_KEY = "mealwiki_local_saved_plans_v1";

export interface CalcDraft {
  people: number;
  budget_krw: number;
  items: PlanItemInput[];
  owned_ingredient_ids: string[];
}

export function readDraft(): CalcDraft | null {
  try {
    const raw = localStorage.getItem(DRAFT_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as CalcDraft;
    if (!Array.isArray(parsed.items) || parsed.items.length === 0) return null;
    return parsed;
  } catch {
    return null;
  }
}

export function saveDraft(draft: CalcDraft): void {
  try {
    localStorage.setItem(DRAFT_KEY, JSON.stringify(draft));
  } catch {
    // ignore quota errors
  }
}

export function readLocalMonthlyBudget(): number {
  try {
    const raw = localStorage.getItem(BUDGET_KEY);
    const n = raw ? Number(raw) : 300_000;
    return Number.isFinite(n) && n >= 30_000 ? n : 300_000;
  } catch {
    return 300_000;
  }
}

export function saveLocalMonthlyBudget(budget: number): void {
  try {
    localStorage.setItem(BUDGET_KEY, String(budget));
  } catch {
    // ignore
  }
}

export function readLocalLedger(): LedgerEntry[] {
  try {
    const raw = localStorage.getItem(LEDGER_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as LedgerEntry[]) : [];
  } catch {
    return [];
  }
}

export function saveLocalLedger(entries: LedgerEntry[]): void {
  try {
    localStorage.setItem(LEDGER_KEY, JSON.stringify(entries.slice(0, 300)));
  } catch {
    // ignore
  }
}

export function clearLocalLedger(): void {
  try {
    localStorage.removeItem(LEDGER_KEY);
  } catch {
    // ignore
  }
}

export function readLocalPlans(): SavedPlan[] {
  try {
    const raw = localStorage.getItem(PLANS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as SavedPlan[]) : [];
  } catch {
    return [];
  }
}

export function saveLocalPlans(plans: SavedPlan[]): void {
  try {
    localStorage.setItem(PLANS_KEY, JSON.stringify(plans.slice(0, 20)));
  } catch {
    // ignore
  }
}
