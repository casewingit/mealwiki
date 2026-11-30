import { ArrowLeft, Download, ExternalLink, ShoppingCart } from "lucide-react";
import type { SharedPlanSnapshot } from "../types";
import { trackAffiliateClick } from "../api";
import { formatGrams, formatKrw, savingsMetaphor } from "../utils/format";

interface SharedPlanViewProps {
  snapshot: SharedPlanSnapshot;
  disclosure: string;
  onImportToCalculator: (snapshot: SharedPlanSnapshot) => void;
  onGoHome: () => void;
}

export function SharedPlanView({
  snapshot,
  disclosure,
  onImportToCalculator,
  onGoHome,
}: SharedPlanViewProps) {
  const calc = snapshot.calculation;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <button type="button" onClick={onGoHome} className="mw-btn-soft">
          <ArrowLeft className="h-4 w-4" /> 내 계산기로 돌아가기
        </button>
        <button
          type="button"
          onClick={() => onImportToCalculator(snapshot)}
          className="mw-btn-primary"
        >
          <Download className="h-4 w-4" /> 이 식단 그대로 내 계산기에 불러오기
        </button>
      </div>

      <section className="rounded-3xl bg-[#191F28] p-6 text-white sm:p-8">
        <span className="inline-block rounded-full bg-emerald-500/20 px-3 py-1 text-xs font-bold text-emerald-200">
          공유된 밀프랩 장보기 플랜 · 조회 {snapshot.view_count}회
        </span>
        <h1 className="mt-3 text-2xl font-extrabold sm:text-3xl">{snapshot.title}</h1>
        <p className="mt-2 text-sm text-slate-300">
          {snapshot.people}인 기준 · 총 {calc.total_servings}끼 · 목표 예산{" "}
          {formatKrw(snapshot.budget_krw)}
        </p>

        <div className="mt-6 grid gap-3 sm:grid-cols-3">
          <div className="rounded-2xl bg-white/10 p-4">
            <span className="text-xs text-slate-300">직접 장보기 예상액</span>
            <div className="mt-1 tabular-nums text-2xl font-extrabold text-emerald-300">
              {formatKrw(calc.total_diy_cost)}
            </div>
            <span className="text-xs text-slate-300">1끼당 {formatKrw(calc.diy_per_serving)}</span>
          </div>
          <div className="rounded-2xl bg-white/10 p-4">
            <span className="text-xs text-slate-300">같은 메뉴 밀키트</span>
            <div className="mt-1 tabular-nums text-2xl font-extrabold text-amber-200">
              {formatKrw(calc.total_mealkit_cost)}
            </div>
            <span className="text-xs text-slate-300">
              직접 만들면 {formatKrw(Math.max(0, calc.savings_vs_mealkit))} 절약
            </span>
          </div>
          <div className="rounded-2xl bg-white/10 p-4">
            <span className="text-xs text-slate-300">배달 음식 대비 절약</span>
            <div className="mt-1 tabular-nums text-2xl font-extrabold text-white">
              {formatKrw(Math.max(0, calc.savings_vs_delivery))}
            </div>
            <span className="text-xs text-emerald-300">
              {savingsMetaphor(calc.savings_vs_delivery)}
            </span>
          </div>
        </div>
      </section>

      <p className="rounded-xl bg-[var(--mw-wash)] px-4 py-2.5 text-xs text-[var(--mw-muted)]">
        {disclosure}
      </p>

      <section className="mw-card p-5 sm:p-6">
        <h2 className="flex items-center gap-2 text-lg font-extrabold text-[var(--mw-ink)]">
          <ShoppingCart className="h-5 w-5 text-[var(--mw-brand)]" />
          장보기 재료 목록
        </h2>
        <ul className="mt-4 divide-y divide-[var(--mw-line)]">
          {calc.shopping_list.map((line) => (
            <li key={line.ingredient_id} className="py-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <strong
                    className={
                      line.owned
                        ? "text-[var(--mw-muted)] line-through"
                        : "text-[var(--mw-ink)]"
                    }
                  >
                    {line.name}
                  </strong>
                  <span className="ml-2 text-xs text-[var(--mw-muted)]">
                    필요 {formatGrams(line.needed_grams, line.unit_label)}
                  </span>
                </div>
                <strong className="tabular-nums text-sm text-[var(--mw-ink)]">
                  {line.owned ? "집에 있음" : formatKrw(line.total_price)}
                </strong>
              </div>
              {!line.owned && (
                <div className="mt-2 flex flex-wrap gap-2">
                  {line.packages.map((pkg) => (
                    <a
                      key={pkg.package_id}
                      href={pkg.coupang_url}
                      target="_blank"
                      rel="noopener noreferrer sponsored"
                      onClick={() => trackAffiliateClick(pkg.package_id, "ingredient")}
                      className="mw-btn-coupang min-h-[32px] text-xs"
                    >
                      {pkg.label} × {pkg.count} ({formatKrw(pkg.subtotal)}){" "}
                      <ExternalLink className="h-3 w-3" />
                    </a>
                  ))}
                </div>
              )}
            </li>
          ))}
        </ul>
      </section>

      <section className="mw-card p-5 sm:p-6">
        <h2 className="text-lg font-extrabold text-[var(--mw-ink)]">포함된 메뉴 & 밀키트 바로가기</h2>
        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          {calc.mealkit_comparisons.map((cmp) => (
            <div
              key={cmp.menu_id}
              className="flex items-center justify-between gap-3 rounded-2xl bg-[var(--mw-wash-2)] p-4"
            >
              <div>
                <p className="font-extrabold text-[var(--mw-ink)]">
                  {cmp.menu_name} ({cmp.servings}끼)
                </p>
                <p className="text-xs text-[var(--mw-muted)]">
                  직접 {formatKrw(cmp.diy_per_serving)}/끼 vs 밀키트{" "}
                  {formatKrw(cmp.mealkit_per_serving)}/끼
                </p>
              </div>
              <a
                href={cmp.mealkit_url}
                target="_blank"
                rel="noopener noreferrer sponsored"
                onClick={() => trackAffiliateClick(cmp.mealkit_id, "mealkit")}
                className="mw-btn-amber shrink-0 text-xs"
              >
                밀키트 보기 <ExternalLink className="h-3.5 w-3.5" />
              </a>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
