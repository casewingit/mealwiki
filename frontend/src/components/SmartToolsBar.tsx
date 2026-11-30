import { useState } from "react";
import { Check, Refrigerator, Sparkles, Wand2 } from "lucide-react";
import { matchFridgeMenus, recommendMealPlans } from "../api";
import type {
  FridgeMenuMatch,
  IngredientDef,
  PlanItemInput,
  RecommendedPlan,
} from "../types";
import { trackEvent } from "../utils/analytics";
import { formatKrw } from "../utils/format";

interface SmartToolsBarProps {
  people: number;
  budgetKrw: number;
  ownedIds: string[];
  ingredients: IngredientDef[];
  onApplyRecommendation: (items: PlanItemInput[], title: string) => void;
  onApplyFridgeMenu: (menuId: string, servings: number, fridgeOwnedIds: string[]) => void;
}

const STYLE_TAGS = ["전체", "다이어트", "자취필수", "4인가족", "초간단", "가성비"];
const SERVING_CHOICES = [4, 5, 6, 8, 10];
const QUICK_FRIDGE_IDS = [
  "rice",
  "eggs",
  "onion",
  "green-onion",
  "soy-sauce",
  "kimchi",
  "tofu",
  "chicken-breast",
  "pork-belly",
  "pork-shoulder",
  "cabbage",
  "potato",
  "carrot",
  "tuna-can",
  "gochujang",
  "mayo",
];

export function SmartToolsBar({
  people,
  budgetKrw,
  ownedIds,
  ingredients,
  onApplyRecommendation,
  onApplyFridgeMenu,
}: SmartToolsBarProps) {
  const [openTool, setOpenTool] = useState<"none" | "budget" | "fridge">("none");

  // Budget auto-recommender state
  const [targetServings, setTargetServings] = useState(Math.max(5, people * 3));
  const [styleTag, setStyleTag] = useState("전체");
  const [recs, setRecs] = useState<RecommendedPlan[] | null>(null);
  const [recLoading, setRecLoading] = useState(false);

  // Fridge matcher state
  const [fridgeIds, setFridgeIds] = useState<string[]>(ownedIds);
  const [fridgeServings, setFridgeServings] = useState(Math.max(3, people * 2));
  const [fridgeMatches, setFridgeMatches] = useState<FridgeMenuMatch[] | null>(null);
  const [fridgeLoading, setFridgeLoading] = useState(false);

  const ingMap = new Map(ingredients.map((i) => [i.id, i]));
  const quickFridgeList = QUICK_FRIDGE_IDS.map((id) => ingMap.get(id)).filter(
    (x): x is IngredientDef => Boolean(x),
  );

  async function runBudgetRecommend(nextServings = targetServings, nextTag = styleTag) {
    setRecLoading(true);
    try {
      const list = await recommendMealPlans({
        people,
        target_servings: nextServings,
        budget_krw: budgetKrw,
        tag: nextTag,
        owned_ingredient_ids: ownedIds,
      });
      setRecs(list);
      trackEvent("auto_recommend_budget", {
        budget_krw: budgetKrw,
        target_servings: nextServings,
        tag: nextTag,
      });
    } finally {
      setRecLoading(false);
    }
  }

  async function runFridgeMatch(nextIds = fridgeIds, nextServings = fridgeServings) {
    setFridgeLoading(true);
    try {
      const res = await matchFridgeMenus({
        owned_ingredient_ids: nextIds,
        servings: nextServings,
      });
      setFridgeMatches(res.matches);
      trackEvent("fridge_match", {
        ingredient_count: nextIds.length,
        servings: nextServings,
      });
    } finally {
      setFridgeLoading(false);
    }
  }

  function toggleTool(tool: "budget" | "fridge") {
    if (openTool === tool) {
      setOpenTool("none");
      return;
    }
    setOpenTool(tool);
    if (tool === "budget") {
      void runBudgetRecommend();
    } else {
      const merged = Array.from(new Set([...fridgeIds, ...ownedIds]));
      setFridgeIds(merged);
      void runFridgeMatch(merged, fridgeServings);
    }
  }

  function toggleFridgeIng(id: string) {
    const next = fridgeIds.includes(id)
      ? fridgeIds.filter((x) => x !== id)
      : [...fridgeIds, id];
    setFridgeIds(next);
    void runFridgeMatch(next, fridgeServings);
  }

  return (
    <section className="space-y-3">
      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          onClick={() => toggleTool("budget")}
          className={`inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-extrabold transition sm:text-sm ${
            openTool === "budget"
              ? "border-[var(--mw-brand)] bg-[var(--mw-brand)] text-white"
              : "border-emerald-900/15 bg-[var(--mw-brand-soft)] text-[var(--mw-brand)] hover:border-[var(--mw-brand)]"
          }`}
        >
          <Wand2 className="h-4 w-4" />
          예산 {formatKrw(budgetKrw)}에 딱 맞는 식단 자동 추천
        </button>

        <button
          type="button"
          onClick={() => toggleTool("fridge")}
          className={`inline-flex items-center gap-1.5 rounded-xl border px-3.5 py-2 text-xs font-extrabold transition sm:text-sm ${
            openTool === "fridge"
              ? "border-[var(--mw-ink)] bg-[var(--mw-ink)] text-white"
              : "border-[var(--mw-line)] bg-white text-[var(--mw-ink)] hover:border-slate-400"
          }`}
        >
          <Refrigerator className="h-4 w-4 text-[var(--mw-brand)]" />
          냉장고 파먹기 (집에 있는 재료로 메뉴 찾기)
        </button>
      </div>

      {/* Budget Auto-Recommender Drawer */}
      {openTool === "budget" && (
        <div className="rounded-3xl border border-emerald-900/15 bg-gradient-to-br from-emerald-50/70 to-white p-5">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="flex items-center gap-1.5 text-base font-extrabold text-[var(--mw-ink)]">
                <Sparkles className="h-4 w-4 text-[var(--mw-brand)]" />
                예산 {formatKrw(budgetKrw)} 맞춤 밀프랩 자동 조합
              </h3>
              <p className="text-xs text-[var(--mw-muted)]">
                공통 재료를 공유해 남는 재료를 최소화하는 조합 Top 3를 실시간 계산합니다.
              </p>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <div className="inline-flex rounded-lg bg-white p-0.5 shadow-2xs">
                {SERVING_CHOICES.map((s) => (
                  <button
                    key={s}
                    type="button"
                    onClick={() => {
                      setTargetServings(s);
                      void runBudgetRecommend(s, styleTag);
                    }}
                    className={`rounded-md px-2.5 py-1 text-xs font-bold ${
                      targetServings === s
                        ? "bg-[var(--mw-brand)] text-white"
                        : "text-[var(--mw-body)]"
                    }`}
                  >
                    {s}끼
                  </button>
                ))}
              </div>
              <select
                value={styleTag}
                onChange={(e) => {
                  setStyleTag(e.target.value);
                  void runBudgetRecommend(targetServings, e.target.value);
                }}
                className="rounded-lg border border-[var(--mw-line)] bg-white px-2.5 py-1.5 text-xs font-bold text-[var(--mw-ink)]"
              >
                {STYLE_TAGS.map((t) => (
                  <option key={t} value={t}>
                    스타일: {t}
                  </option>
                ))}
              </select>
            </div>
          </div>

          {recLoading ? (
            <p className="mt-4 text-xs font-semibold text-[var(--mw-muted)]">
              최적 식단 조합 계산 중...
            </p>
          ) : (
            <div className="mt-4 grid gap-3 md:grid-cols-3">
              {(recs ?? []).map((plan) => (
                <div
                  key={plan.title}
                  className="flex flex-col justify-between rounded-2xl border border-[var(--mw-line)] bg-white p-4 shadow-2xs"
                >
                  <div>
                    <div className="flex items-center justify-between gap-2">
                      <span
                        className={`rounded-md px-2 py-0.5 text-[11px] font-extrabold ${
                          plan.fits_budget
                            ? "bg-emerald-100 text-emerald-900"
                            : "bg-amber-100 text-amber-900"
                        }`}
                      >
                        {plan.fits_budget
                          ? `예산 ${formatKrw(plan.budget_remaining)} 남음`
                          : `예산 ${formatKrw(Math.abs(plan.budget_remaining))} 초과`}
                      </span>
                      <span className="tabular-nums text-xs font-extrabold text-[var(--mw-brand)]">
                        1끼 {formatKrw(plan.diy_per_serving)}
                      </span>
                    </div>
                    <h4 className="mt-2 text-sm font-extrabold text-[var(--mw-ink)]">
                      {plan.title}
                    </h4>
                    <p className="mt-1 text-xs text-[var(--mw-muted)]">{plan.reason}</p>
                    <p className="mt-2 tabular-nums text-xs font-bold text-[var(--mw-body)]">
                      총 장보기 {formatKrw(plan.total_diy_cost)} · 배달 대비{" "}
                      <span className="text-[var(--mw-brand)]">
                        {formatKrw(Math.max(0, plan.savings_vs_delivery))} 절약
                      </span>
                    </p>
                  </div>

                  <button
                    type="button"
                    onClick={() => {
                      onApplyRecommendation(plan.items, plan.title);
                      setOpenTool("none");
                    }}
                    className="mw-btn-primary mt-3 min-h-[36px] w-full text-xs"
                  >
                    이 식단 적용하기
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      {/* Fridge-First Drawer */}
      {openTool === "fridge" && (
        <div className="rounded-3xl border border-[var(--mw-line)] bg-[var(--mw-wash-2)] p-5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-base font-extrabold text-[var(--mw-ink)]">
                지금 냉장고에 있는 재료를 눌러보세요
              </h3>
              <p className="text-xs text-[var(--mw-muted)]">
                선택한 재료를 빼고 <strong>부족한 재료만 쿠팡에서 살 때의 최저가</strong>로 메뉴를
                추천해 드립니다.
              </p>
            </div>
            <div className="flex items-center gap-1.5 text-xs font-bold">
              <span className="text-[var(--mw-muted)]">만들 양:</span>
              {[2, 3, 4, 5].map((s) => (
                <button
                  key={s}
                  type="button"
                  onClick={() => {
                    setFridgeServings(s);
                    void runFridgeMatch(fridgeIds, s);
                  }}
                  className={`rounded-md px-2 py-1 ${
                    fridgeServings === s
                      ? "bg-[var(--mw-ink)] text-white"
                      : "bg-white text-[var(--mw-body)]"
                  }`}
                >
                  {s}끼
                </button>
              ))}
            </div>
          </div>

          <div className="mt-3 flex flex-wrap gap-1.5">
            {quickFridgeList.map((ing) => {
              const selected = fridgeIds.includes(ing.id);
              return (
                <button
                  key={ing.id}
                  type="button"
                  onClick={() => toggleFridgeIng(ing.id)}
                  className={`inline-flex items-center gap-1 rounded-full px-3 py-1.5 text-xs font-bold transition ${
                    selected
                      ? "bg-[var(--mw-brand)] text-white"
                      : "bg-white text-[var(--mw-body)] hover:bg-slate-100"
                  }`}
                >
                  {selected && <Check className="h-3 w-3" />}
                  {ing.name.split(" (")[0]}
                </button>
              );
            })}
          </div>

          {fridgeLoading ? (
            <p className="mt-4 text-xs text-[var(--mw-muted)]">냉장고 맞춤 메뉴 찾는 중...</p>
          ) : (
            <div className="mt-4 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
              {(fridgeMatches ?? []).map((m) => (
                <div
                  key={m.menu_id}
                  className="flex flex-col justify-between rounded-2xl bg-white p-4 shadow-2xs"
                >
                  <div>
                    <div className="flex items-center justify-between gap-2">
                      <span className="rounded-md bg-emerald-100 px-2 py-0.5 text-[11px] font-extrabold text-emerald-900">
                        재료 {m.match_percent}% 보유
                      </span>
                      <span className="tabular-nums text-xs font-extrabold text-[var(--mw-ink)]">
                        추가 약 {formatKrw(m.extra_cost_krw)}
                      </span>
                    </div>
                    <h4 className="mt-2 text-sm font-extrabold text-[var(--mw-ink)]">
                      {m.menu_name}
                    </h4>
                    {m.missing_ingredients.length > 0 ? (
                      <p className="mt-1 text-[11.5px] text-[var(--mw-muted)]">
                        부족: {m.missing_ingredients.join(", ")}
                      </p>
                    ) : (
                      <p className="mt-1 text-[11.5px] font-bold text-[var(--mw-brand)]">
                        추가 구매 없이 바로 요리 가능!
                      </p>
                    )}
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      onApplyFridgeMenu(m.menu_id, fridgeServings, fridgeIds);
                      setOpenTool("none");
                    }}
                    className="mw-btn-soft mt-3 min-h-[34px] w-full justify-center text-xs"
                  >
                    부족한 재료만 장보기 계산 ({fridgeServings}끼)
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  );
}
