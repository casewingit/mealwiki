import { useEffect, useState } from "react";
import { Check, Copy, Link2, MessageCircle, Share2, ShieldCheck, X } from "lucide-react";
import { createShareLink } from "../api";
import type { CalculateResponse, PlanItemInput } from "../types";
import { trackEvent } from "../utils/analytics";
import { formatGrams, formatKrw, savingsMetaphor } from "../utils/format";

declare global {
  interface Window {
    Kakao?: {
      isInitialized: () => boolean;
      init: (key: string) => void;
      Share?: {
        sendDefault: (options: Record<string, unknown>) => void;
      };
    };
  }
}

interface ShareModalProps {
  open: boolean;
  onClose: () => void;
  people: number;
  budgetKrw: number;
  items: PlanItemInput[];
  ownedIngredientIds: string[];
  calculation: CalculateResponse;
  kakaoJsKey: string | null;
}

export function ShareModal({
  open,
  onClose,
  people,
  budgetKrw,
  items,
  ownedIngredientIds,
  calculation,
  kakaoJsKey,
}: ShareModalProps) {
  const defaultTitle =
    calculation.mealkit_comparisons.length === 1
      ? `${calculation.mealkit_comparisons[0].menu_name} ${calculation.total_servings}끼 밀프랩`
      : `이번 주 밀프랩 ${calculation.total_servings}끼 장보기`;

  const [title, setTitle] = useState(defaultTitle);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [shareUrl, setShareUrl] = useState<string | null>(null);
  const [copiedType, setCopiedType] = useState<"url" | "text" | null>(null);

  useEffect(() => {
    if (open) {
      setTitle(defaultTitle);
      setShareUrl(null);
      setError(null);
      setCopiedType(null);
    }
  }, [open, defaultTitle]);

  useEffect(() => {
    if (!open || !kakaoJsKey) return;
    if (window.Kakao) {
      if (!window.Kakao.isInitialized()) {
        window.Kakao.init(kakaoJsKey);
      }
      return;
    }
    const script = document.createElement("script");
    script.src = "https://t1.kakaocdn.net/kakao_js_sdk/2.7.2/kakao.min.js";
    script.async = true;
    script.onload = () => {
      if (window.Kakao && !window.Kakao.isInitialized()) {
        window.Kakao.init(kakaoJsKey);
      }
    };
    document.head.appendChild(script);
  }, [open, kakaoJsKey]);

  if (!open) return null;

  async function ensureShareUrl(): Promise<string | null> {
    if (shareUrl) return shareUrl;
    setLoading(true);
    setError(null);
    try {
      const res = await createShareLink({
        title: title.trim() || defaultTitle,
        people,
        budget_krw: budgetKrw,
        items,
        owned_ingredient_ids: ownedIngredientIds,
      });
      setShareUrl(res.share_url);
      return res.share_url;
    } catch (err) {
      setError(err instanceof Error ? err.message : "공유 링크 생성 실패");
      return null;
    } finally {
      setLoading(false);
    }
  }

  function buildKakaoSummaryText(url: string): string {
    const menuLine = calculation.mealkit_comparisons
      .map((m) => `• ${m.menu_name} (${m.servings}끼)`)
      .join("\n");
    const buyLines = calculation.shopping_list
      .filter((s) => !s.owned)
      .slice(0, 8)
      .map(
        (s) =>
          `- ${s.name}: ${s.packages.map((p) => `${p.label}×${p.count}`).join(" + ")} (${formatGrams(s.needed_grams, s.unit_label)} 필요)`,
      )
      .join("\n");

    return [
      `🍱 [${title.trim() || defaultTitle}]`,
      menuLine,
      "",
      `💰 직접 장보기: ${formatKrw(calculation.total_diy_cost)} (1끼 ${formatKrw(calculation.diy_per_serving)})`,
      `📦 밀키트 대비 ${formatKrw(Math.max(0, calculation.savings_vs_mealkit))} 절약 / 배달 대비 ${formatKrw(Math.max(0, calculation.savings_vs_delivery))} 절약 (${savingsMetaphor(calculation.savings_vs_delivery)})`,
      "",
      "🛒 살 재료 목록:",
      buyLines || "- 집에 있는 재료로 해결 가능!",
      "",
      `👉 장보기 체크리스트 & 쿠팡 비교 보기:\n${url}`,
    ].join("\n");
  }

  async function handleCopyUrl() {
    const url = await ensureShareUrl();
    if (!url) return;
    await navigator.clipboard.writeText(url);
    trackEvent("share_plan", { method: "copy_url", servings: calculation.total_servings });
    setCopiedType("url");
    setTimeout(() => setCopiedType(null), 2200);
  }

  async function handleCopyText() {
    const url = await ensureShareUrl();
    if (!url) return;
    await navigator.clipboard.writeText(buildKakaoSummaryText(url));
    trackEvent("share_plan", { method: "copy_text", servings: calculation.total_servings });
    setCopiedType("text");
    setTimeout(() => setCopiedType(null), 2200);
  }

  async function handleKakaoOrNativeShare() {
    const url = await ensureShareUrl();
    if (!url) return;

    if (kakaoJsKey && window.Kakao?.Share) {
      trackEvent("share_plan", { method: "kakao_sdk", servings: calculation.total_servings });
      window.Kakao.Share.sendDefault({
        objectType: "feed",
        content: {
          title: title.trim() || defaultTitle,
          description: `총 ${calculation.total_servings}끼 / 직접 장보기 ${formatKrw(calculation.total_diy_cost)} (1끼 ${formatKrw(calculation.diy_per_serving)}) / 배달 대비 ${formatKrw(Math.max(0, calculation.savings_vs_delivery))} 절약`,
          imageUrl: `${window.location.origin}/og-card.svg`,
          link: { mobileWebUrl: url, webUrl: url },
        },
        buttons: [
          {
            title: "장보기 리스트 보기",
            link: { mobileWebUrl: url, webUrl: url },
          },
        ],
      });
      return;
    }

    if (navigator.share) {
      try {
        await navigator.share({
          title: title.trim() || defaultTitle,
          text: buildKakaoSummaryText(url),
          url,
        });
        return;
      } catch {
        // user cancelled native share -> fall back to text copy
      }
    }

    await navigator.clipboard.writeText(buildKakaoSummaryText(url));
    setCopiedType("text");
    setTimeout(() => setCopiedType(null), 2500);
  }

  return (
    <div
      className="fixed inset-0 z-50 grid place-items-center bg-slate-900/50 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="share-modal-title"
    >
      <div className="w-full max-w-lg rounded-3xl bg-white p-6 shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 id="share-modal-title" className="text-xl font-extrabold text-[var(--mw-ink)]">
              지인 / 카카오톡으로 장보기 공유
            </h2>
            <p className="mt-1 text-xs text-[var(--mw-muted)]">
              가족, 룸메이트에게 장보기 리스트와 밀키트 비교표를 바로 보낼 수 있습니다.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1.5 text-[var(--mw-muted)] hover:bg-[var(--mw-wash)]"
            aria-label="닫기"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <div className="mt-4">
          <label className="mb-1.5 block text-xs font-bold text-[var(--mw-body)]">
            공유 카드 제목
          </label>
          <input
            type="text"
            maxLength={60}
            value={title}
            onChange={(e) => {
              setTitle(e.target.value);
              setShareUrl(null);
            }}
            className="mw-input"
            placeholder="예: 이번 주 자취 5끼 밀프랩"
          />
        </div>

        <div className="mt-4 rounded-2xl bg-[var(--mw-wash)] p-4 text-xs text-[var(--mw-body)]">
          <div className="flex items-center justify-between font-bold text-[var(--mw-ink)]">
            <span>총 {calculation.total_servings}끼 계획</span>
            <span className="tabular-nums text-[var(--mw-brand)]">
              장보기 {formatKrw(calculation.total_diy_cost)} (1끼 {formatKrw(calculation.diy_per_serving)})
            </span>
          </div>
          <p className="mt-1.5 text-[var(--mw-muted)]">
            배달 대비 {formatKrw(Math.max(0, calculation.savings_vs_delivery))} 절약 / 밀키트 대비{" "}
            {formatKrw(Math.max(0, calculation.savings_vs_mealkit))} 절약
          </p>
        </div>

        <div className="mt-3 flex items-start gap-2 rounded-xl bg-emerald-50/70 px-3.5 py-2.5 text-[11.5px] text-emerald-900">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[var(--mw-brand)]" />
          <span>
            공유 링크에는 <strong>이 장보기 계산 결과만</strong> 담기며, 개인 요리가계부, 캘린더, 계정
            정보는 일절 포함되지 않습니다 (30일 후 자동 만료).
          </span>
        </div>

        {error && (
          <p className="mt-3 rounded-xl bg-[var(--mw-danger-soft)] px-3.5 py-2 text-xs font-semibold text-[var(--mw-danger)]">
            {error}
          </p>
        )}

        {shareUrl && (
          <div className="mt-3 flex items-center gap-2 rounded-xl border border-[var(--mw-line)] bg-slate-50 px-3 py-2 text-xs">
            <Link2 className="h-4 w-4 shrink-0 text-[var(--mw-brand)]" />
            <span className="truncate font-mono text-[var(--mw-ink)]">{shareUrl}</span>
          </div>
        )}

        <div className="mt-5 grid gap-2.5 sm:grid-cols-2">
          <button
            type="button"
            disabled={loading}
            onClick={() => void handleKakaoOrNativeShare()}
            className="flex min-h-[46px] items-center justify-center gap-2 rounded-xl bg-[#FEE500] px-4 text-sm font-extrabold text-[#191919] transition hover:brightness-95 disabled:opacity-60 sm:col-span-2"
          >
            {kakaoJsKey ? (
              <MessageCircle className="h-4 w-4" />
            ) : (
              <Share2 className="h-4 w-4" />
            )}
            {loading
              ? "공유 링크 생성 중..."
              : kakaoJsKey
                ? "카카오톡으로 바로 보내기"
                : "카카오톡 / 공유 시트로 보내기"}
          </button>

          <button
            type="button"
            disabled={loading}
            onClick={() => void handleCopyText()}
            className="mw-btn-soft justify-center"
          >
            {copiedType === "text" ? (
              <>
                <Check className="h-4 w-4 text-[var(--mw-brand)]" /> 카톡용 요약 복사됨!
              </>
            ) : (
              <>
                <Copy className="h-4 w-4" /> 카톡용 텍스트 복사
              </>
            )}
          </button>

          <button
            type="button"
            disabled={loading}
            onClick={() => void handleCopyUrl()}
            className="mw-btn-soft justify-center"
          >
            {copiedType === "url" ? (
              <>
                <Check className="h-4 w-4 text-[var(--mw-brand)]" /> 링크 복사됨!
              </>
            ) : (
              <>
                <Link2 className="h-4 w-4" /> 공유 링크만 복사
              </>
            )}
          </button>
        </div>
      </div>
    </div>
  );
}
