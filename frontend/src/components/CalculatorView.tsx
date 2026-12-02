import { useState } from "react";
import {
  BookmarkPlus,
  CalendarPlus,
  Check,
  ChefHat,
  Clock,
  ExternalLink,
  Flame,
  Minus,
  Package,
  Plus,
  Recycle,
  Refrigerator,
  Scale,
  Share2,
  ShoppingBag,
  ShoppingCart,
  Sparkles,
  Trash2,
} from "lucide-react";
import type {
  BootstrapResponse,
  CalculateResponse,
  PlanItemInput,
  PresetDef,
} from "../types";
import { trackAffiliateClick } from "../api";
import { formatGrams, formatKrw, savingsMetaphor } from "../utils/format";
import {
  CoupangBannerBlock,
  CoupangDisclosure,
  KitchenEssentialsStrip,
} from "./AffiliateBlocks";
import { SmartToolsBar } from "./SmartToolsBar";

interface CalculatorViewProps {
  bootstrap: BootstrapResponse;
  people: number;
  budgetKrw: number;
  items: PlanItemInput[];
  ownedIds: string[];
  calculation: CalculateResponse | null;
  calculating: boolean;
  calcError: string | null;
  onChangePeople: (n: number) => void;
  onChangeBudget: (n: number) => void;
  onChangeItems: (items: PlanItemInput[]) => void;
  onToggleOwned: (ingredientId: string) => void;
  onApplyPreset: (preset: PresetDef) => void;
  onApplySmartPlan: (items: PlanItemInput[], title: string, nextOwnedIds?: string[]) => void;
  onOpenShare: () => void;
  onSaveToLedger: (mode: "mealprep" | "mealkit") => void;
  onSavePlan: () => void;
  savedToast: string | null;
}

const BUDGET_QUICK_PICKS = [20_000, 30_000, 50_000, 80_000];

export function CalculatorView({
  bootstrap,
  people,
  budgetKrw,
  items,
  ownedIds,
  calculation,
  calculating,
  calcError,
  onChangePeople,
  onChangeBudget,
  onChangeItems,
  onToggleOwned,
  onApplyPreset,
  onApplySmartPlan,
  onOpenShare,
  onSaveToLedger,
  onSavePlan,
  savedToast,
}: CalculatorViewProps) {
  const [selectedAddMenu, setSelectedAddMenu] = useState<string>(
    bootstrap.menus[1]?.id || bootstrap.menus[0]?.id || "",
  );
  const [activeSubView, setActiveSubView] = useState<"both" | "shopping" | "compare">("both");
  const [cartedPkgIds, setCartedPkgIds] = useState<string[]>([]);

  const menuMap = new Map(bootstrap.menus.map((m) => [m.id, m]));
  const ownedSet = new Set(ownedIds);
  const cartedSet = new Set(cartedPkgIds);
  const popularMap = new Map(bootstrap.popular_clicks.map((c) => [c.item_key, c.click_count]));

  function toggleCarted(pkgId: string) {
    setCartedPkgIds((prev) =>
      prev.includes(pkgId) ? prev.filter((id) => id !== pkgId) : [...prev, pkgId],
    );
  }

  function markCarted(pkgId: string) {
    setCartedPkgIds((prev) => (prev.includes(pkgId) ? prev : [...prev, pkgId]));
  }

  function addMenu(menuId: string, servings = Math.max(2, people * 2)) {
    if (!menuId) return;
    const existing = items.find((i) => i.menu_id === menuId);
    if (existing) {
      onChangeItems(
        items.map((i) =>
          i.menu_id === menuId ? { ...i, servings: Math.min(40, i.servings + servings) } : i,
        ),
      );
    } else {
      onChangeItems([...items, { menu_id: menuId, servings: Math.min(40, servings) }]);
    }
  }

  function updateServings(menuId: string, delta: number) {
    onChangeItems(
      items
        .map((i) =>
          i.menu_id === menuId
            ? { ...i, servings: Math.max(1, Math.min(40, i.servings + delta)) }
            : i,
        ),
    );
  }

  function removeMenu(menuId: string) {
    if (items.length <= 1) return;
    onChangeItems(items.filter((i) => i.menu_id !== menuId));
  }

  const remaining = calculation?.budget_remaining ?? 0;
  const overBudget = calculation ? remaining < 0 : false;

  // Group shopping list by category
  const categories = ["단백질", "채소", "주식, 면", "양념, 소스"];
  const groupedShopping = categories
    .map((cat) => ({
      category: cat,
      lines: (calculation?.shopping_list || []).filter((l) => l.category === cat),
    }))
    .filter((g) => g.lines.length > 0);

  // Average nutrition & cooking/storage notes for selected plan
  const totalWeightedServings = items.reduce((s, i) => s + i.servings, 0) || 1;
  const avgKcal = Math.round(
    items.reduce((s, i) => s + (menuMap.get(i.menu_id)?.kcal_per_serving ?? 0) * i.servings, 0) /
      totalWeightedServings,
  );
  const avgProtein = Math.round(
    items.reduce(
      (s, i) => s + (menuMap.get(i.menu_id)?.protein_g_per_serving ?? 0) * i.servings,
      0,
    ) / totalWeightedServings,
  );

  // Shopping progress counter
  const buyablePkgIds = (calculation?.shopping_list || [])
    .filter((l) => !l.owned)
    .flatMap((l) => l.packages.map((p) => p.package_id));
  const cartedCount = buyablePkgIds.filter((id) => cartedSet.has(id)).length;

  // Visual 3-way price comparison percentages
  const maxComparePrice = Math.max(
    1,
    calculation?.total_delivery_cost ?? 1,
    calculation?.total_mealkit_cost ?? 1,
    calculation?.total_diy_cost ?? 1,
  );
  const diyPct = calculation
    ? Math.max(8, Math.round((calculation.total_diy_cost / maxComparePrice) * 100))
    : 0;
  const mkPct = calculation
    ? Math.max(8, Math.round((calculation.total_mealkit_cost / maxComparePrice) * 100))
    : 0;
  const deliverySavePct =
    calculation && calculation.total_delivery_cost > 0
      ? Math.max(
          0,
          Math.round((calculation.savings_vs_delivery / calculation.total_delivery_cost) * 100),
        )
      : 0;

  return (
    <div className="space-y-8">
      {/* Hero + One-click Presets */}
      <section className="space-y-4">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div className="max-w-2xl">
            <p className="text-xs font-extrabold tracking-wide text-[var(--mw-brand)]">
              로그인 없이 3초 계산 / 자취생, 주부 식비 방어 도구
            </p>
            <h1 className="mt-1 text-2xl font-extrabold leading-tight tracking-tight text-[var(--mw-ink)] sm:text-4xl">
              몇 끼 만들지 고르면,
              <br className="sm:hidden" /> 쿠팡 장보기 팩과 밀키트를 한눈에
            </h1>
            <p className="mt-2 text-sm text-[var(--mw-muted)] sm:text-base">
              재료 그램 수를 실제 판매 단위(500g, 1kg 팩) 최저가 조합으로 자동 환산하고, 같은 메뉴
              밀키트 가격과 나란히 비교해 드립니다.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={onOpenShare}
              disabled={!calculation}
              className="mw-btn-soft"
            >
              <Share2 className="h-4 w-4 text-[var(--mw-brand)]" />
              카톡 / 링크 공유
            </button>
            <button
              type="button"
              onClick={onSavePlan}
              disabled={!calculation}
              className="mw-btn-soft"
            >
              <BookmarkPlus className="h-4 w-4" />
              플랜 저장
            </button>
            <button
              type="button"
              onClick={() => onSaveToLedger("mealprep")}
              disabled={!calculation}
              className="mw-btn-primary"
            >
              <CalendarPlus className="h-4 w-4" />
              요리가계부에 기록
            </button>
          </div>
        </div>

        {savedToast && (
          <div className="flex items-center gap-2 rounded-xl bg-[var(--mw-brand-soft)] px-4 py-2.5 text-sm font-bold text-[var(--mw-brand)]">
            <Check className="h-4 w-4" />
            {savedToast}
          </div>
        )}

        {/* Quick Budget Presets */}
        <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {bootstrap.presets.map((preset) => (
            <button
              key={preset.id}
              type="button"
              onClick={() => onApplyPreset(preset)}
              className="group rounded-2xl border border-[var(--mw-line)] bg-[var(--mw-wash-2)] p-3.5 text-left transition hover:border-[var(--mw-brand)] hover:bg-white"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="rounded-md bg-white px-2 py-0.5 text-[11px] font-bold text-[var(--mw-brand)] shadow-2xs">
                  {preset.badge}
                </span>
                <span className="tabular-nums text-xs font-extrabold text-[var(--mw-ink)]">
                  예산 {formatKrw(preset.budget_krw)}
                </span>
              </div>
              <p className="mt-2 text-sm font-extrabold text-[var(--mw-ink)] group-hover:text-[var(--mw-brand)]">
                {preset.title}
              </p>
              <p className="mt-1 text-xs leading-relaxed text-[var(--mw-muted)]">
                {preset.description}
              </p>
            </button>
          ))}
        </div>

        {/* Smart Auto-Recommend & Fridge Matcher */}
        <SmartToolsBar
          people={people}
          budgetKrw={budgetKrw}
          ownedIds={ownedIds}
          ingredients={bootstrap.ingredients}
          onApplyRecommendation={(nextItems, title) => onApplySmartPlan(nextItems, title)}
          onApplyFridgeMenu={(menuId, servings, fridgeOwnedIds) => {
            const name = menuMap.get(menuId)?.name ?? "냉장고 맞춤 메뉴";
            onApplySmartPlan([{ menu_id: menuId, servings }], `${name} (냉장고 파먹기)`, fridgeOwnedIds);
          }}
        />
      </section>

      {/* Main Controls Grid */}
      <section className="grid gap-5 lg:grid-cols-12">
        {/* Left: Plan Controls */}
        <div className="mw-surface space-y-5 p-5 sm:p-6 lg:col-span-5">
          <div className="flex items-center justify-between">
            <h2 className="text-base font-extrabold text-[var(--mw-ink)]">1. 인원 / 예산 설정</h2>
            <span className="text-xs font-semibold text-[var(--mw-muted)]">
              여러 메뉴를 섞으면 공통 재료를 자동 합산!
            </span>
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="rounded-2xl bg-white p-3.5">
              <span className="block text-xs font-bold text-[var(--mw-muted)]">가구 인원</span>
              <div className="mt-2 flex items-center justify-between">
                <button
                  type="button"
                  onClick={() => onChangePeople(Math.max(1, people - 1))}
                  className="grid h-8 w-8 place-items-center rounded-lg bg-[var(--mw-wash)] text-[var(--mw-ink)] hover:bg-slate-200"
                  aria-label="인원 감소"
                >
                  <Minus className="h-4 w-4" />
                </button>
                <span className="tabular-nums text-lg font-extrabold text-[var(--mw-ink)]">
                  {people}인
                </span>
                <button
                  type="button"
                  onClick={() => onChangePeople(Math.min(12, people + 1))}
                  className="grid h-8 w-8 place-items-center rounded-lg bg-[var(--mw-wash)] text-[var(--mw-ink)] hover:bg-slate-200"
                  aria-label="인원 증가"
                >
                  <Plus className="h-4 w-4" />
                </button>
              </div>
            </div>

            <div className="rounded-2xl bg-white p-3.5">
              <span className="block text-xs font-bold text-[var(--mw-muted)]">목표 장보기 예산</span>
              <div className="mt-1.5 tabular-nums text-lg font-extrabold text-[var(--mw-brand)]">
                {formatKrw(budgetKrw)}
              </div>
              <input
                type="range"
                min={10000}
                max={150000}
                step={5000}
                value={Math.min(150000, budgetKrw)}
                onChange={(e) => onChangeBudget(Number(e.target.value))}
                className="mw-range mt-1.5 w-full"
                aria-label="목표 장보기 예산 슬라이더"
              />
            </div>
          </div>

          <div className="flex flex-wrap gap-1.5">
            {BUDGET_QUICK_PICKS.map((val) => (
              <button
                key={val}
                type="button"
                onClick={() => onChangeBudget(val)}
                className={`rounded-lg px-2.5 py-1 text-xs font-bold transition ${
                  budgetKrw === val
                    ? "bg-[var(--mw-ink)] text-white"
                    : "bg-white text-[var(--mw-body)] hover:bg-slate-100"
                }`}
              >
                {val / 10000}만원
              </button>
            ))}
          </div>

          {/* Menu list */}
          <div className="space-y-2.5 border-t border-[var(--mw-line)] pt-4">
            <h2 className="text-base font-extrabold text-[var(--mw-ink)]">
              2. 만들 메뉴 & 끼니 수
            </h2>

            <ul className="space-y-2">
              {items.map((item) => {
                const menu = menuMap.get(item.menu_id);
                if (!menu) return null;
                return (
                  <li
                    key={item.menu_id}
                    className="flex items-center justify-between gap-2 rounded-2xl bg-white px-3.5 py-3"
                  >
                    <div className="min-w-0">
                      <p className="truncate text-sm font-extrabold text-[var(--mw-ink)]">
                        {menu.name}
                      </p>
                      <p className="text-[11.5px] text-[var(--mw-muted)]">
                        조리 약 {menu.cook_time_min}분 / 1인분 {menu.kcal_per_serving}kcal / 단백질{" "}
                        {menu.protein_g_per_serving}g
                      </p>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      <button
                        type="button"
                        onClick={() => updateServings(item.menu_id, -1)}
                        className="grid h-7 w-7 place-items-center rounded-lg bg-[var(--mw-wash)] text-[var(--mw-ink)] hover:bg-slate-200"
                        aria-label="끼니 감소"
                      >
                        <Minus className="h-3.5 w-3.5" />
                      </button>
                      <span className="w-11 text-center tabular-nums text-sm font-extrabold text-[var(--mw-ink)]">
                        {item.servings}끼
                      </span>
                      <button
                        type="button"
                        onClick={() => updateServings(item.menu_id, 1)}
                        className="grid h-7 w-7 place-items-center rounded-lg bg-[var(--mw-wash)] text-[var(--mw-ink)] hover:bg-slate-200"
                        aria-label="끼니 증가"
                      >
                        <Plus className="h-3.5 w-3.5" />
                      </button>
                      {items.length > 1 && (
                        <button
                          type="button"
                          onClick={() => removeMenu(item.menu_id)}
                          className="ml-1 grid h-7 w-7 place-items-center rounded-lg text-[var(--mw-muted)] hover:bg-[var(--mw-danger-soft)] hover:text-[var(--mw-danger)]"
                          aria-label="메뉴 제거"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      )}
                    </div>
                  </li>
                );
              })}
            </ul>

            <div className="flex gap-2 pt-1">
              <select
                value={selectedAddMenu}
                onChange={(e) => setSelectedAddMenu(e.target.value)}
                className="mw-input flex-1 text-sm"
                aria-label="추가할 메뉴 선택"
              >
                {bootstrap.menus.map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.name} ({m.tags.slice(0, 2).join(", ")})
                  </option>
                ))}
              </select>
              <button
                type="button"
                onClick={() => addMenu(selectedAddMenu, Math.max(2, people * 2))}
                className="mw-btn-primary shrink-0 px-4"
              >
                <Plus className="h-4 w-4" /> 추가
              </button>
            </div>
          </div>
        </div>

        {/* Right: Real-time Summary Dashboard */}
        <div className="flex flex-col justify-between space-y-4 lg:col-span-7">
          {calcError && (
            <div className="rounded-2xl bg-[var(--mw-danger-soft)] p-4 text-sm font-semibold text-[var(--mw-danger)]">
              {calcError}
            </div>
          )}

          {calculation ? (
            <>
              <div className="grid gap-3.5 sm:grid-cols-2">
                {/* DIY Cost Card */}
                <div className="rounded-3xl bg-[#191F28] p-5 text-white">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-semibold text-slate-300">
                      직접 밀프랩 장보기 ({calculation.total_servings}끼)
                    </span>
                    <span
                      className={`rounded-full px-2.5 py-0.5 text-[11px] font-extrabold ${
                        overBudget
                          ? "bg-rose-500/20 text-rose-200"
                          : "bg-emerald-500/20 text-emerald-200"
                      }`}
                    >
                      {overBudget
                        ? `예산 ${formatKrw(Math.abs(remaining))} 초과`
                        : `예산 ${formatKrw(remaining)} 남음`}
                    </span>
                  </div>
                  <div className="mt-2 tabular-nums text-3xl font-extrabold tracking-tight">
                    {formatKrw(calculation.total_diy_cost)}
                  </div>
                  <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-slate-300">
                    <strong className="text-emerald-300">
                      1끼당 {formatKrw(calculation.diy_per_serving)}
                    </strong>
                    {calculation.owned_savings > 0 && (
                      <span>집 재료 체크로 -{formatKrw(calculation.owned_savings)}</span>
                    )}
                    <span className="inline-flex items-center gap-1">
                      <Clock className="h-3.5 w-3.5" /> 한 번에 약 {calculation.total_cook_time_min}분
                    </span>
                  </div>
                </div>

                {/* Mealkit vs Delivery Savings Card */}
                <div className="rounded-3xl border border-amber-200 bg-[var(--mw-amber-soft)] p-5">
                  <div className="flex items-center justify-between">
                    <span className="text-xs font-bold text-amber-900">
                      같은 메뉴 밀키트로 사면?
                    </span>
                    <span className="rounded-full bg-white px-2.5 py-0.5 text-[11px] font-extrabold text-[var(--mw-amber)]">
                      1끼당 {formatKrw(calculation.mealkit_per_serving)}
                    </span>
                  </div>
                  <div className="mt-2 tabular-nums text-3xl font-extrabold tracking-tight text-[var(--mw-ink)]">
                    {formatKrw(calculation.total_mealkit_cost)}
                  </div>
                  <p className="mt-2 text-xs font-bold text-amber-900">
                    {calculation.savings_vs_mealkit > 0
                      ? `직접 만들면 밀키트보다 ${formatKrw(calculation.savings_vs_mealkit)} 절약 (${savingsMetaphor(calculation.savings_vs_mealkit)})`
                      : "소량 조리라 밀키트와 가격 차이가 거의 없어요! 간편하게 밀키트도 추천"}
                  </p>
                </div>
              </div>

              {/* Visual 3-way Price Bar + Delivery Defense CTA */}
              <div className="space-y-4 rounded-2xl border border-emerald-900/10 bg-[var(--mw-brand-soft)] px-5 py-4">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <p className="text-xs font-bold text-[var(--mw-brand)]">
                      배달 대비{" "}
                      <strong className="rounded bg-white px-1.5 py-0.5 text-[var(--mw-brand)]">
                        {deliverySavePct}% 절약
                      </strong>{" "}
                      / 평균 1끼 약 {avgKcal}kcal / 단백질 {avgProtein}g
                    </p>
                    <p className="mt-1 text-lg font-extrabold text-[var(--mw-ink)]">
                      총{" "}
                      <span className="tabular-nums text-[var(--mw-brand)]">
                        {formatKrw(Math.max(0, calculation.savings_vs_delivery))}
                      </span>{" "}
                      절약 / {savingsMetaphor(calculation.savings_vs_delivery)}
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => onSaveToLedger("mealprep")}
                      className="mw-btn-primary min-h-[38px] px-3.5 text-xs"
                    >
                      직접 만들기로 가계부 기록
                    </button>
                    <button
                      type="button"
                      onClick={() => onSaveToLedger("mealkit")}
                      className="mw-btn-amber text-xs"
                    >
                      밀키트로 기록
                    </button>
                  </div>
                </div>

                {/* 3-bar cost visual comparison */}
                <div className="space-y-2 rounded-xl bg-white/80 p-3.5 text-xs">
                  <div className="grid grid-cols-[72px_1fr_76px] items-center gap-2">
                    <span className="font-bold text-[var(--mw-muted)]">배달 음식</span>
                    <div className="h-2.5 overflow-hidden rounded-full bg-slate-100">
                      <div className="h-full w-full rounded-full bg-slate-300" />
                    </div>
                    <span className="text-right tabular-nums font-bold text-[var(--mw-muted)]">
                      {formatKrw(calculation.total_delivery_cost)}
                    </span>
                  </div>
                  <div className="grid grid-cols-[72px_1fr_76px] items-center gap-2">
                    <span className="font-bold text-amber-800">밀키트</span>
                    <div className="h-2.5 overflow-hidden rounded-full bg-slate-100">
                      <div
                        className="h-full rounded-full bg-amber-400 transition-all"
                        style={{ width: `${mkPct}%` }}
                      />
                    </div>
                    <span className="text-right tabular-nums font-bold text-amber-900">
                      {formatKrw(calculation.total_mealkit_cost)}
                    </span>
                  </div>
                  <div className="grid grid-cols-[72px_1fr_76px] items-center gap-2">
                    <span className="font-extrabold text-[var(--mw-brand)]">직접 밀프랩</span>
                    <div className="h-2.5 overflow-hidden rounded-full bg-slate-100">
                      <div
                        className="h-full rounded-full bg-[var(--mw-brand)] transition-all"
                        style={{ width: `${diyPct}%` }}
                      />
                    </div>
                    <span className="text-right tabular-nums font-extrabold text-[var(--mw-brand)]">
                      {formatKrw(calculation.total_diy_cost)}
                    </span>
                  </div>
                </div>
              </div>

              {/* Leftover Smart Suggestions */}
              {calculation.leftover_suggestions.length > 0 && (
                <div className="rounded-2xl border border-[var(--mw-line)] bg-white p-4 sm:p-5">
                  <div className="flex items-center gap-2">
                    <Recycle className="h-4 w-4 text-[var(--mw-brand)]" />
                    <h3 className="text-sm font-extrabold text-[var(--mw-ink)]">
                      남는 재료 0원 도전! 남은 재료로 이어서 만들기 좋은 메뉴
                    </h3>
                  </div>
                  <div className="mt-3 grid gap-2.5 sm:grid-cols-3">
                    {calculation.leftover_suggestions.map((sug) => (
                      <div
                        key={sug.menu_id}
                        className="flex flex-col justify-between rounded-xl bg-[var(--mw-wash-2)] p-3"
                      >
                        <div>
                          <p className="text-sm font-extrabold text-[var(--mw-ink)]">
                            {sug.menu_name}
                          </p>
                          <div className="mt-1.5 flex flex-wrap gap-1">
                            {sug.matched_ingredients.slice(0, 3).map((m) => (
                              <span
                                key={m}
                                className="rounded bg-emerald-100/80 px-1.5 py-0.5 text-[10.5px] font-bold text-emerald-900"
                              >
                                {m}
                              </span>
                            ))}
                          </div>
                        </div>
                        <button
                          type="button"
                          onClick={() => addMenu(sug.menu_id, 2)}
                          className="mt-3 inline-flex items-center justify-center gap-1 rounded-lg bg-white px-2.5 py-1.5 text-xs font-bold text-[var(--mw-brand)] shadow-2xs hover:bg-[var(--mw-brand)] hover:text-white"
                        >
                          <Plus className="h-3.5 w-3.5" /> 2끼 추가 (+약{" "}
                          {formatKrw(sug.estimated_extra_cost)})
                        </button>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </>
          ) : (
            <div className="mw-surface grid min-h-[260px] place-items-center p-8 text-sm text-[var(--mw-muted)]">
              {calculating ? "최저가 포장 조합을 계산하고 있어요..." : "메뉴를 선택해 주세요."}
            </div>
          )}
        </div>
      </section>

      {/* Coupang Disclosure */}
      <CoupangDisclosure
        text={bootstrap.affiliates.coupang_disclosure}
        priceUpdatedAt={bootstrap.affiliates.price_updated_at}
      />

      {/* View Switcher for Mobile / Focused Reading */}
      {calculation && (
        <>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="inline-flex rounded-xl bg-[var(--mw-wash)] p-1 text-xs font-bold">
              {(
                [
                  ["both", "전체 보기 (장보기 + 밀키트 비교)"],
                  ["shopping", "장보기 환산 리스트만"],
                  ["compare", "밀키트 vs 직접 비교만"],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  type="button"
                  onClick={() => setActiveSubView(id)}
                  className={`rounded-lg px-3 py-1.5 transition ${
                    activeSubView === id
                      ? "bg-white text-[var(--mw-ink)] shadow-2xs"
                      : "text-[var(--mw-muted)]"
                  }`}
                >
                  {label}
                </button>
              ))}
            </div>
            <span className="text-xs text-[var(--mw-muted)]">
              💡 이미 집에 있는 재료에 체크하면 총액에서 즉시 차감됩니다.
            </span>
          </div>

          {/* Section A: Shopping List with Package Conversion */}
          {(activeSubView === "both" || activeSubView === "shopping") && (
            <section className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <ShoppingCart className="h-5 w-5 text-[var(--mw-brand)]" />
                  <h2 className="text-xl font-extrabold text-[var(--mw-ink)]">
                    쿠팡 구매 단위 환산 장보기 리스트
                  </h2>
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  {buyablePkgIds.length > 0 && (
                    <span className="inline-flex items-center gap-1.5 rounded-full bg-[var(--mw-brand-soft)] px-3 py-1 text-xs font-extrabold text-[var(--mw-brand)]">
                      <ShoppingBag className="h-3.5 w-3.5" />
                      쿠팡 장바구니 담기 {cartedCount}/{buyablePkgIds.length} 완료
                    </span>
                  )}
                  <span className="text-xs font-semibold text-[var(--mw-muted)]">
                    최저가 포장 조합 자동 계산
                  </span>
                </div>
              </div>

              <div className="grid gap-4 md:grid-cols-2">
                {groupedShopping.map((group) => (
                  <div key={group.category} className="mw-card p-4 sm:p-5">
                    <h3 className="mb-3 flex items-center justify-between border-b border-[var(--mw-line)] pb-2 text-sm font-extrabold text-[var(--mw-ink)]">
                      <span>{group.category}</span>
                      <span className="text-xs font-semibold text-[var(--mw-muted)]">
                        {group.lines.filter((l) => !l.owned).length}개 구매 예정
                      </span>
                    </h3>

                    <ul className="divide-y divide-[var(--mw-line)]">
                      {group.lines.map((line) => {
                        const isOwned = ownedSet.has(line.ingredient_id);
                        return (
                          <li key={line.ingredient_id} className="py-3 first:pt-0 last:pb-0">
                            <div className="flex items-start justify-between gap-3">
                              <label className="flex cursor-pointer items-start gap-2.5">
                                <input
                                  type="checkbox"
                                  checked={isOwned}
                                  onChange={() => onToggleOwned(line.ingredient_id)}
                                  className="mt-1 h-4 w-4 accent-[var(--mw-brand)]"
                                />
                                <div>
                                  <span
                                    className={`text-sm font-extrabold ${
                                      isOwned
                                        ? "text-[var(--mw-muted)] line-through"
                                        : "text-[var(--mw-ink)]"
                                    }`}
                                  >
                                    {line.name}
                                  </span>
                                  <span className="ml-2 text-xs font-semibold text-[var(--mw-muted)]">
                                    필요 {formatGrams(line.needed_grams, line.unit_label)}
                                  </span>
                                  {!isOwned && line.leftover_grams > 0 && (
                                    <span className="ml-1.5 rounded bg-amber-50 px-1.5 py-0.5 text-[11px] font-bold text-amber-800">
                                      남음 {formatGrams(line.leftover_grams, line.unit_label)}
                                    </span>
                                  )}
                                </div>
                              </label>
                              <span
                                className={`shrink-0 tabular-nums text-sm font-extrabold ${
                                  isOwned ? "text-[var(--mw-muted)]" : "text-[var(--mw-ink)]"
                                }`}
                              >
                                {isOwned ? "집에 있음" : formatKrw(line.total_price)}
                              </span>
                            </div>

                            {!isOwned && (
                              <div className="mt-2.5 space-y-1.5 pl-6">
                                {line.packages.map((pkg) => {
                                  const isCarted = cartedSet.has(pkg.package_id);
                                  const isPopular = (popularMap.get(pkg.package_id) ?? 0) >= 3;
                                  return (
                                    <div
                                      key={pkg.package_id}
                                      className={`flex flex-wrap items-center justify-between gap-2 rounded-xl px-3 py-2 transition ${
                                        isCarted
                                          ? "bg-emerald-50/70 ring-1 ring-emerald-200"
                                          : "bg-[var(--mw-wash-2)]"
                                      }`}
                                    >
                                      <div className="flex flex-wrap items-center gap-1.5 text-xs text-[var(--mw-body)]">
                                        <span className="font-bold text-[var(--mw-ink)]">
                                          {pkg.label} × {pkg.count}
                                        </span>
                                        <span className="tabular-nums text-[var(--mw-muted)]">
                                          ({formatKrw(pkg.subtotal)})
                                        </span>
                                        {isPopular && (
                                          <span className="inline-flex items-center gap-0.5 rounded bg-amber-100 px-1.5 py-0.5 text-[10px] font-extrabold text-amber-800">
                                            <Flame className="h-2.5 w-2.5" /> 인기
                                          </span>
                                        )}
                                      </div>
                                      <div className="flex items-center gap-2">
                                        <button
                                          type="button"
                                          onClick={() => toggleCarted(pkg.package_id)}
                                          className={`rounded-lg px-2 py-1 text-[11px] font-bold transition ${
                                            isCarted
                                              ? "bg-[var(--mw-brand)] text-white"
                                              : "bg-white text-[var(--mw-muted)] hover:text-[var(--mw-ink)]"
                                          }`}
                                          title="장바구니에 담았는지 체크"
                                        >
                                          {isCarted ? "담음 ✓" : "담기 체크"}
                                        </button>
                                        <a
                                          href={pkg.coupang_url}
                                          target="_blank"
                                          rel="noopener noreferrer sponsored"
                                          onClick={() => {
                                            markCarted(pkg.package_id);
                                            trackAffiliateClick(pkg.package_id, "ingredient");
                                          }}
                                          className="mw-btn-coupang min-h-[30px] px-2.5 text-xs"
                                        >
                                          쿠팡 보기 <ExternalLink className="h-3 w-3" />
                                        </a>
                                        <a
                                          href={pkg.fallback_url}
                                          target="_blank"
                                          rel="noopener noreferrer sponsored"
                                          onClick={() => {
                                            markCarted(pkg.package_id);
                                            trackAffiliateClick(pkg.package_id, "ingredient");
                                          }}
                                          className="text-[11px] font-semibold text-[var(--mw-muted)] underline hover:text-[var(--mw-ink)]"
                                        >
                                          대체
                                        </a>
                                      </div>
                                    </div>
                                  );
                                })}
                              </div>
                            )}
                          </li>
                        );
                      })}
                    </ul>
                  </div>
                ))}
              </div>
            </section>
          )}

          {/* Section B: Mealkit vs DIY Side-by-Side Comparison */}
          {(activeSubView === "both" || activeSubView === "compare") && (
            <section className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Scale className="h-5 w-5 text-[var(--mw-amber)]" />
                  <h2 className="text-xl font-extrabold text-[var(--mw-ink)]">
                    밀키트 vs 직접 밀프랩 나란히 비교
                  </h2>
                </div>
                <span className="text-xs font-semibold text-[var(--mw-muted)]">
                  귀찮은 날엔 밀키트, 식비 아낄 땐 직접 만들기 — 상황에 맞게 바로 선택하세요
                </span>
              </div>

              <div className="grid gap-4 lg:grid-cols-2">
                {calculation.mealkit_comparisons.map((cmp) => (
                  <div key={cmp.menu_id} className="mw-card overflow-hidden">
                    <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--mw-line)] bg-[var(--mw-wash-2)] px-5 py-3.5">
                      <div>
                        <h3 className="text-base font-extrabold text-[var(--mw-ink)]">
                          {cmp.menu_name}
                        </h3>
                        <p className="text-xs text-[var(--mw-muted)]">
                          {cmp.servings}끼 기준 비교 / 배달 시 약{" "}
                          {formatKrw(cmp.delivery_estimated_total)}
                        </p>
                      </div>
                      {cmp.savings_vs_mealkit > 0 && (
                        <span className="rounded-full bg-[var(--mw-brand-soft)] px-3 py-1 text-xs font-extrabold text-[var(--mw-brand)]">
                          직접 만들면 {formatKrw(cmp.savings_vs_mealkit)} 저렴
                        </span>
                      )}
                    </div>

                    <div className="grid divide-y divide-[var(--mw-line)] sm:grid-cols-2 sm:divide-x sm:divide-y-0">
                      {/* DIY Side */}
                      <div className="flex flex-col justify-between p-5">
                        <div>
                          <div className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--mw-brand-soft)] px-2.5 py-1 text-xs font-extrabold text-[var(--mw-brand)]">
                            <ChefHat className="h-3.5 w-3.5" /> 직접 밀프랩
                          </div>
                          <div className="mt-3 tabular-nums text-2xl font-extrabold text-[var(--mw-ink)]">
                            {formatKrw(cmp.diy_per_serving)}
                            <span className="ml-1 text-xs font-semibold text-[var(--mw-muted)]">
                              / 1끼
                            </span>
                          </div>
                          <ul className="mt-3 space-y-1.5 text-xs text-[var(--mw-body)]">
                            <li>
                              • 총 재료비(비중): <strong>{formatKrw(cmp.diy_estimated_total)}</strong>
                            </li>
                            <li>• 조리 시간: 한 번에 약 {cmp.diy_cook_time_min}분</li>
                            <li>• 장점: 압도적 가성비, 간, 단백질 양 조절 자유</li>
                          </ul>
                        </div>
                        <button
                          type="button"
                          onClick={() => setActiveSubView("shopping")}
                          className="mw-btn-soft mt-4 w-full justify-center text-xs"
                        >
                          위 장보기 재료로 담기
                        </button>
                      </div>

                      {/* Mealkit Side */}
                      <div className="flex flex-col justify-between bg-amber-50/35 p-5">
                        <div>
                          <div className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--mw-amber-soft)] px-2.5 py-1 text-xs font-extrabold text-[var(--mw-amber)]">
                            <Package className="h-3.5 w-3.5" /> 쿠팡 밀키트
                          </div>
                          <div className="mt-3 tabular-nums text-2xl font-extrabold text-[var(--mw-ink)]">
                            {formatKrw(cmp.mealkit_per_serving)}
                            <span className="ml-1 text-xs font-semibold text-[var(--mw-muted)]">
                              / 1끼
                            </span>
                          </div>
                          <ul className="mt-3 space-y-1.5 text-xs text-[var(--mw-body)]">
                            <li>
                              • {cmp.mealkit_name} × <strong>{cmp.mealkit_packs_needed}팩</strong> (
                              {formatKrw(cmp.mealkit_total_price)})
                            </li>
                            <li>• 조리 시간: 약 {cmp.mealkit_cook_time_min}분 컷</li>
                            <li>• 장점: 재료 손질, 남은 야채 걱정 0%</li>
                          </ul>
                        </div>
                        <div className="mt-4 flex items-center gap-2">
                          <a
                            href={cmp.mealkit_url}
                            target="_blank"
                            rel="noopener noreferrer sponsored"
                            onClick={() => trackAffiliateClick(cmp.mealkit_id, "mealkit")}
                            className="mw-btn-amber flex-1"
                          >
                            밀키트 최저가 보기 <ExternalLink className="h-3.5 w-3.5" />
                          </a>
                          <a
                            href={cmp.mealkit_fallback_url}
                            target="_blank"
                            rel="noopener noreferrer sponsored"
                            onClick={() => trackAffiliateClick(cmp.mealkit_id, "mealkit")}
                            className="text-[11px] font-semibold text-[var(--mw-muted)] underline"
                          >
                            대체
                          </a>
                        </div>
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}
        </>
      )}

      {/* Kitchen-Counter Storage & Prep Guide */}
      {items.length > 0 && (
        <details className="mw-card group p-5">
          <summary className="flex list-none items-center justify-between gap-2 text-sm font-extrabold text-[var(--mw-ink)]">
            <span className="flex items-center gap-2">
              <Refrigerator className="h-4 w-4 text-[var(--mw-brand)]" />
              선택한 메뉴 소분 / 보관 / 조리 꿀팁 펼쳐보기 ({items.length}종)
            </span>
            <span className="text-xs font-semibold text-[var(--mw-brand)] group-open:hidden">
              펼치기
            </span>
            <span className="hidden text-xs font-semibold text-[var(--mw-muted)] group-open:inline">
              접기
            </span>
          </summary>
          <div className="mt-4 grid gap-3 sm:grid-cols-2">
            {items.map((item) => {
              const m = menuMap.get(item.menu_id);
              if (!m) return null;
              return (
                <div key={m.id} className="rounded-2xl bg-[var(--mw-wash-2)] p-4 text-xs">
                  <p className="text-sm font-extrabold text-[var(--mw-ink)]">
                    {m.name} ({item.servings}끼)
                  </p>
                  <p className="mt-1.5 font-semibold text-[var(--mw-brand)]">
                    🧊 보관: {m.storage_note}
                  </p>
                  <p className="mt-1 leading-relaxed text-[var(--mw-body)]">💡 {m.prep_tip}</p>
                </div>
              );
            })}
          </div>
        </details>
      )}

      {/* High-margin Cross-Sell: Kitchen Essentials */}
      <KitchenEssentialsStrip
        essentials={bootstrap.affiliates.kitchen_essentials}
        disclosure={bootstrap.affiliates.coupang_disclosure}
        popularClicks={bootstrap.popular_clicks}
      />

      {/* Optional Coupang Dynamic Carousel Banner */}
      <CoupangBannerBlock
        banner={bootstrap.affiliates.coupang_banner}
        disclosure={bootstrap.affiliates.coupang_disclosure}
      />

      {/* Retention Tip Banner */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-[var(--mw-line)] bg-[var(--mw-wash-2)] px-5 py-4 text-xs text-[var(--mw-muted)]">
        <span className="flex items-center gap-2">
          <Sparkles className="h-4 w-4 text-[var(--mw-brand)]" />
          영양 정보(칼로리, 단백질)는 식품안전나라 표준 영양성분 기준 참고치이며, 실제 브랜드, 조리법에
          따라 달라질 수 있습니다.
        </span>
      </div>
    </div>
  );
}
