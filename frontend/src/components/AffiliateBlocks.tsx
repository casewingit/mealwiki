import { ExternalLink, Flame, Sparkles } from "lucide-react";
import type { ClickStat, CoupangBannerConfig, KitchenEssential } from "../types";
import { trackAffiliateClick } from "../api";

export function CoupangDisclosure({
  text,
  priceUpdatedAt,
}: {
  text: string;
  priceUpdatedAt: string;
}) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-[var(--mw-wash)] px-4 py-2.5 text-xs text-[var(--mw-muted)]">
      <span>{text}</span>
      <span className="font-semibold text-[var(--mw-body)]">
        예상가 기준일: {priceUpdatedAt} (실제 가격은 쿠팡 상품 페이지 기준)
      </span>
    </div>
  );
}

export function KitchenEssentialsStrip({
  essentials,
  disclosure,
  popularClicks,
}: {
  essentials: KitchenEssential[];
  disclosure: string;
  popularClicks: ClickStat[];
}) {
  if (essentials.length === 0) return null;

  const clickMap = new Map(popularClicks.map((c) => [c.item_key, c.click_count]));

  return (
    <section className="rounded-3xl bg-gradient-to-br from-emerald-50/90 to-teal-50/70 p-5 sm:p-7">
      <div className="mb-4 flex flex-wrap items-baseline justify-between gap-2">
        <div className="flex items-center gap-2">
          <Sparkles className="h-5 w-5 text-[var(--mw-brand)]" />
          <h2 className="text-lg font-extrabold text-[var(--mw-ink)]">
            밀프랩 성공률을 2배 올리는 주방 필수템
          </h2>
        </div>
        <span className="text-xs text-[var(--mw-muted)]">{disclosure}</span>
      </div>

      <div className="grid gap-3.5 sm:grid-cols-2 lg:grid-cols-4">
        {essentials.map((item) => {
          const clicks = clickMap.get(item.id) ?? 0;
          return (
            <a
              key={item.id}
              href={item.url}
              target="_blank"
              rel="noopener noreferrer sponsored"
              onClick={() => trackAffiliateClick(item.id, "essential")}
              className="group flex flex-col justify-between rounded-2xl border border-emerald-900/10 bg-white p-4 no-underline transition hover:-translate-y-0.5 hover:border-[var(--mw-brand)]"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <span className="rounded-md bg-[var(--mw-wash)] px-2 py-0.5 text-[11.5px] font-bold text-[var(--mw-body)]">
                    {item.badge}
                  </span>
                  {clicks >= 3 ? (
                    <span className="inline-flex items-center gap-0.5 text-[11px] font-bold text-amber-700">
                      <Flame className="h-3 w-3" /> 인기
                    </span>
                  ) : (
                    <span className="text-[11.5px] font-semibold text-[var(--mw-brand)]">
                      {item.price_hint}
                    </span>
                  )}
                </div>
                <h3 className="mt-2.5 text-[15px] font-bold leading-snug text-[var(--mw-ink)]">
                  {item.title}
                </h3>
                <p className="mt-1.5 text-xs leading-relaxed text-[var(--mw-muted)]">
                  {item.description}
                </p>
              </div>
              <span className="mt-4 inline-flex w-fit items-center gap-1 rounded-lg bg-[var(--mw-brand-soft)] px-3 py-1.5 text-xs font-bold text-[var(--mw-brand)] transition group-hover:bg-[var(--mw-brand)] group-hover:text-white">
                쿠팡에서 보기 <ExternalLink className="h-3.5 w-3.5" />
              </span>
            </a>
          );
        })}
      </div>
    </section>
  );
}

export function CoupangBannerBlock({
  banner,
  disclosure,
}: {
  banner: CoupangBannerConfig;
  disclosure: string;
}) {
  if (!banner.enabled || !banner.src) return null;

  return (
    <section className="rounded-2xl bg-[var(--mw-wash)] p-4 sm:p-5">
      <div className="mb-2 flex items-center justify-between gap-2 text-xs text-[var(--mw-muted)]">
        <span className="font-semibold text-[var(--mw-body)]">쿠팡 로켓프레시 · 식품 추천</span>
        <span>{disclosure}</span>
      </div>
      <div
        className="overflow-hidden rounded-xl bg-white"
        style={{ height: `${banner.height || 140}px` }}
      >
        <iframe
          src={banner.src}
          title="쿠팡 파트너스 추천 상품"
          className="h-full w-full border-0"
          referrerPolicy="unsafe-url"
          loading="lazy"
        />
      </div>
    </section>
  );
}
