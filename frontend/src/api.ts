import { trackEvent } from "./utils/analytics";
import type {
  AuthUserView,
  BootstrapResponse,
  CalculateResponse,
  CreateLedgerEntryInput,
  FridgeMenuMatch,
  LedgerEntry,
  LedgerSummaryResponse,
  PlanItemInput,
  RecommendedPlan,
  SavedPlan,
  SharedPlanSnapshot,
} from "./types";

const MUTATING_HEADERS: Record<string, string> = {
  "Content-Type": "application/json",
  "X-Requested-With": "MealWiki",
};

async function parseJsonOrThrow<T>(resp: Response): Promise<T> {
  const data = await resp.json().catch(() => ({}));
  if (!resp.ok) {
    const msg =
      typeof (data as { error?: string }).error === "string"
        ? (data as { error: string }).error
        : `요청 처리 중 오류가 발생했습니다 (${resp.status})`;
    throw new Error(msg);
  }
  return data as T;
}

export async function fetchBootstrap(): Promise<BootstrapResponse> {
  const resp = await fetch("/api/bootstrap", { credentials: "same-origin" });
  return parseJsonOrThrow<BootstrapResponse>(resp);
}

export async function calculateMealPlan(payload: {
  people: number;
  budget_krw: number;
  items: PlanItemInput[];
  owned_ingredient_ids: string[];
}): Promise<CalculateResponse> {
  const resp = await fetch("/api/calculate", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  return parseJsonOrThrow<CalculateResponse>(resp);
}

export async function recommendMealPlans(payload: {
  people: number;
  target_servings: number;
  budget_krw: number;
  tag: string;
  owned_ingredient_ids: string[];
}): Promise<RecommendedPlan[]> {
  const resp = await fetch("/api/recommend", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  const data = await parseJsonOrThrow<{ recommendations: RecommendedPlan[] }>(resp);
  return data.recommendations;
}

export async function matchFridgeMenus(payload: {
  owned_ingredient_ids: string[];
  servings: number;
}): Promise<{ servings: number; matches: FridgeMenuMatch[] }> {
  const resp = await fetch("/api/fridge", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  return parseJsonOrThrow<{ servings: number; matches: FridgeMenuMatch[] }>(resp);
}

export async function logout(): Promise<void> {
  await fetch("/api/auth/logout", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
  });
}

export async function updateAccount(payload: {
  nickname?: string;
  monthly_budget?: number;
}): Promise<AuthUserView> {
  const resp = await fetch("/api/account", {
    method: "PUT",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  return parseJsonOrThrow<AuthUserView>(resp);
}

export async function deleteAccount(): Promise<void> {
  const resp = await fetch("/api/account", {
    method: "DELETE",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
  });
  await parseJsonOrThrow(resp);
}

export async function fetchLedger(month: string): Promise<LedgerSummaryResponse> {
  const resp = await fetch(`/api/ledger?month=${encodeURIComponent(month)}`, {
    credentials: "same-origin",
  });
  return parseJsonOrThrow<LedgerSummaryResponse>(resp);
}

export async function createLedgerEntry(
  payload: CreateLedgerEntryInput,
): Promise<LedgerEntry> {
  const resp = await fetch("/api/ledger", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  return parseJsonOrThrow<LedgerEntry>(resp);
}

export async function importLocalLedger(
  entries: CreateLedgerEntryInput[],
): Promise<{ imported: number }> {
  const resp = await fetch("/api/ledger/import", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify({ entries }),
  });
  return parseJsonOrThrow<{ imported: number }>(resp);
}

export async function deleteLedgerEntry(id: string): Promise<void> {
  const resp = await fetch(`/api/ledger/${encodeURIComponent(id)}`, {
    method: "DELETE",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
  });
  await parseJsonOrThrow(resp);
}

export async function fetchSavedPlans(): Promise<SavedPlan[]> {
  const resp = await fetch("/api/plans", { credentials: "same-origin" });
  const data = await parseJsonOrThrow<{ plans: SavedPlan[] }>(resp);
  return data.plans;
}

export async function createSavedPlan(payload: {
  title: string;
  budget_krw: number;
  people: number;
  items: PlanItemInput[];
  owned_ingredient_ids: string[];
}): Promise<SavedPlan> {
  const resp = await fetch("/api/plans", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  return parseJsonOrThrow<SavedPlan>(resp);
}

export async function deleteSavedPlan(id: string): Promise<void> {
  const resp = await fetch(`/api/plans/${encodeURIComponent(id)}`, {
    method: "DELETE",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
  });
  await parseJsonOrThrow(resp);
}

export async function createShareLink(payload: {
  title: string;
  people: number;
  budget_krw: number;
  items: PlanItemInput[];
  owned_ingredient_ids: string[];
}): Promise<{ share_code: string; share_url: string; expires_at: string }> {
  const resp = await fetch("/api/share", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    body: JSON.stringify(payload),
  });
  return parseJsonOrThrow(resp);
}

export async function fetchSharedPlan(code: string): Promise<SharedPlanSnapshot> {
  const resp = await fetch(`/api/share/${encodeURIComponent(code)}`, {
    credentials: "same-origin",
  });
  return parseJsonOrThrow<SharedPlanSnapshot>(resp);
}

export function trackAffiliateClick(
  item_key: string,
  item_type: "ingredient" | "mealkit" | "essential",
): void {
  trackEvent("click_coupang_link", { item_key, item_type });
  void fetch("/api/clicks", {
    method: "POST",
    credentials: "same-origin",
    headers: MUTATING_HEADERS,
    keepalive: true,
    body: JSON.stringify({ item_key, item_type }),
  }).catch(() => {});
}
