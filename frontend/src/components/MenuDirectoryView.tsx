import { useMemo, useState } from "react";
import { Calculator, Clock, Flame, Refrigerator, Search } from "lucide-react";
import type { IngredientDef, MenuDef } from "../types";
import { formatGrams, formatKrw } from "../utils/format";

interface MenuDirectoryViewProps {
  menus: MenuDef[];
  ingredients: IngredientDef[];
  focusedMenuId: string | null;
  onFocusMenu: (menuId: string | null) => void;
  onCalculateWithMenu: (menuId: string, servings: number) => void;
}

const TAG_FILTERS = [
  "전체",
  "밀프랩",
  "다이어트",
  "자취필수",
  "4인가족",
  "초간단",
  "가성비",
  "도시락",
  "집밥",
];

export function MenuDirectoryView({
  menus,
  ingredients,
  focusedMenuId,
  onFocusMenu,
  onCalculateWithMenu,
}: MenuDirectoryViewProps) {
  const [tag, setTag] = useState("전체");
  const [query, setQuery] = useState("");

  const ingMap = useMemo(() => new Map(ingredients.map((i) => [i.id, i])), [ingredients]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return menus.filter((m) => {
      if (tag !== "전체" && !m.tags.includes(tag)) return false;
      if (q && !m.name.toLowerCase().includes(q) && !m.subtitle.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [menus, tag, query]);

  const focused = focusedMenuId ? menus.find((m) => m.id === focusedMenuId) ?? null : null;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-xs font-extrabold text-[var(--mw-brand)]">
            자취생 / 다이어터 / 4인 가족 검증 레시피
          </p>
          <h1 className="mt-1 text-2xl font-extrabold text-[var(--mw-ink)] sm:text-3xl">
            밀프랩 메뉴 도감 ({menus.length}선)
          </h1>
          <p className="mt-1 text-sm text-[var(--mw-muted)]">
            메뉴를 눌러 1인분 재료 그램 수, 보관 기간, 밀키트 단가를 확인하고 바로 장보기 계산을
            시작해 보세요.
          </p>
        </div>

        <div className="relative w-full sm:w-64">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-[var(--mw-muted)]" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="메뉴 검색 (예: 닭가슴살, 카레)"
            className="mw-input pl-9 text-sm"
          />
        </div>
      </div>

      <div className="flex flex-wrap gap-1.5">
        {TAG_FILTERS.map((t) => (
          <button
            key={t}
            type="button"
            onClick={() => setTag(t)}
            className={`rounded-lg px-3 py-1.5 text-xs font-bold transition ${
              tag === t
                ? "bg-[var(--mw-ink)] text-white"
                : "bg-[var(--mw-wash)] text-[var(--mw-body)] hover:bg-slate-200"
            }`}
          >
            {t}
          </button>
        ))}
      </div>

      {/* Focused Menu Detail Panel (matches /menu/{id} SEO route) */}
      {focused && (
        <section className="rounded-3xl border border-emerald-900/15 bg-gradient-to-br from-emerald-50/60 to-white p-5 sm:p-7">
          <div className="flex flex-wrap items-start justify-between gap-4">
            <div>
              <div className="flex flex-wrap gap-1.5">
                {focused.tags.map((t) => (
                  <span
                    key={t}
                    className="rounded-md bg-white px-2 py-0.5 text-[11px] font-bold text-[var(--mw-brand)] shadow-2xs"
                  >
                    #{t}
                  </span>
                ))}
              </div>
              <h2 className="mt-2 text-2xl font-extrabold text-[var(--mw-ink)]">{focused.name}</h2>
              <p className="mt-1 text-sm text-[var(--mw-body)]">{focused.subtitle}</p>
            </div>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => onCalculateWithMenu(focused.id, 5)}
                className="mw-btn-primary"
              >
                <Calculator className="h-4 w-4" /> 이 메뉴 5끼 장보기 계산
              </button>
              <button
                type="button"
                onClick={() => onFocusMenu(null)}
                className="mw-btn-soft"
              >
                접기
              </button>
            </div>
          </div>

          <div className="mt-5 grid gap-4 md:grid-cols-3">
            <div className="rounded-2xl bg-white p-4 shadow-2xs">
              <h3 className="text-xs font-extrabold text-[var(--mw-muted)]">1인분 기준 재료</h3>
              <ul className="mt-2.5 space-y-1.5 text-sm">
                {focused.ingredients.map((r) => {
                  const def = ingMap.get(r.ingredient_id);
                  return (
                    <li key={r.ingredient_id} className="flex justify-between">
                      <span className="font-semibold text-[var(--mw-ink)]">
                        {def?.name ?? r.ingredient_id}
                      </span>
                      <span className="tabular-nums text-[var(--mw-muted)]">
                        {formatGrams(r.grams_per_serving, def?.unit_label ?? "g")}
                      </span>
                    </li>
                  );
                })}
              </ul>
            </div>

            <div className="rounded-2xl bg-white p-4 shadow-2xs">
              <h3 className="text-xs font-extrabold text-[var(--mw-muted)]">조리 / 보관 팁</h3>
              <p className="mt-2.5 text-sm font-semibold text-[var(--mw-ink)]">
                <Refrigerator className="mr-1.5 inline h-4 w-4 text-[var(--mw-brand)]" />
                {focused.storage_note}
              </p>
              <p className="mt-2 text-xs leading-relaxed text-[var(--mw-body)]">
                💡 {focused.prep_tip}
              </p>
              <p className="mt-3 text-[11.5px] text-[var(--mw-muted)]">
                영양 참고치(1인분): 약 {focused.kcal_per_serving}kcal / 단백질{" "}
                {focused.protein_g_per_serving}g
              </p>
            </div>

            <div className="rounded-2xl bg-amber-50/70 p-4">
              <h3 className="text-xs font-extrabold text-amber-900">비교 밀키트 / 배달가</h3>
              <p className="mt-2.5 text-sm font-extrabold text-[var(--mw-ink)]">
                {focused.mealkit.name}
              </p>
              <p className="mt-1 tabular-nums text-sm font-bold text-[var(--mw-amber)]">
                {formatKrw(focused.mealkit.price)} ({focused.mealkit.servings}인분 / 1끼{" "}
                {formatKrw(Math.round(focused.mealkit.price / focused.mealkit.servings))})
              </p>
              <p className="mt-2 text-xs text-[var(--mw-muted)]">
                배달 평균가: 1인분 약 {formatKrw(focused.delivery_price_per_serving)}
              </p>
            </div>
          </div>
        </section>
      )}

      {/* Menu Grid */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {filtered.map((m) => (
          <article
            key={m.id}
            className="mw-card flex flex-col justify-between p-5 transition hover:border-[var(--mw-brand)]"
          >
            <div>
              <div className="flex flex-wrap gap-1.5">
                {m.tags.map((t) => (
                  <span
                    key={t}
                    className="rounded-md bg-[var(--mw-wash)] px-2 py-0.5 text-[11px] font-bold text-[var(--mw-body)]"
                  >
                    {t}
                  </span>
                ))}
              </div>
              <button
                type="button"
                onClick={() => onFocusMenu(m.id)}
                className="mt-2.5 block text-left text-lg font-extrabold text-[var(--mw-ink)] hover:text-[var(--mw-brand)]"
              >
                {m.name}
              </button>
              <p className="mt-1 text-xs text-[var(--mw-muted)]">{m.subtitle}</p>

              <div className="mt-3 flex flex-wrap gap-3 text-xs font-semibold text-[var(--mw-body)]">
                <span className="inline-flex items-center gap-1">
                  <Clock className="h-3.5 w-3.5 text-[var(--mw-brand)]" /> {m.cook_time_min}분
                </span>
                <span className="inline-flex items-center gap-1">
                  <Flame className="h-3.5 w-3.5 text-amber-600" /> {m.kcal_per_serving}kcal / 단백질{" "}
                  {m.protein_g_per_serving}g
                </span>
              </div>
            </div>

            <div className="mt-4 flex items-center justify-between gap-2 border-t border-[var(--mw-line)] pt-3">
              <button
                type="button"
                onClick={() => onFocusMenu(m.id)}
                className="text-xs font-bold text-[var(--mw-muted)] hover:text-[var(--mw-ink)]"
              >
                재료, 보관 팁 보기
              </button>
              <button
                type="button"
                onClick={() => onCalculateWithMenu(m.id, 5)}
                className="mw-btn-coupang min-h-[32px] text-xs"
              >
                5끼 계산하기
              </button>
            </div>
          </article>
        ))}
      </div>
    </div>
  );
}
