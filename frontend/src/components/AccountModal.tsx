import { useEffect, useState } from "react";
import { AlertTriangle, Check, Lock, LogIn, LogOut, ShieldCheck, Trash2, X } from "lucide-react";
import type { AuthUserView } from "../types";

interface AccountModalProps {
  open: boolean;
  onClose: () => void;
  auth: AuthUserView;
  onUpdateAccount: (payload: { nickname: string; monthly_budget: number }) => Promise<void>;
  onLogout: () => Promise<void>;
  onDeleteAccount: () => Promise<void>;
}

export function AccountModal({
  open,
  onClose,
  auth,
  onUpdateAccount,
  onLogout,
  onDeleteAccount,
}: AccountModalProps) {
  const [nickname, setNickname] = useState(auth.nickname || "밀위키 셰프");
  const [monthlyBudget, setMonthlyBudget] = useState(auth.monthly_budget || 300000);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      setNickname(auth.nickname || "밀위키 셰프");
      setMonthlyBudget(auth.monthly_budget || 300000);
      setSaved(false);
      setConfirmDelete(false);
      setError(null);
    }
  }, [open, auth]);

  if (!open) return null;

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onUpdateAccount({
        nickname: nickname.trim() || "익명 셰프",
        monthly_budget: monthlyBudget,
      });
      setSaved(true);
      setTimeout(() => setSaved(false), 2000);
    } catch (err) {
      setError(err instanceof Error ? err.message : "저장에 실패했습니다.");
    } finally {
      setSaving(false);
    }
  }

  return (
    <div
      className="fixed inset-0 z-50 grid place-items-center bg-slate-900/50 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="account-modal-title"
    >
      <div className="w-full max-w-md rounded-3xl bg-white p-6 shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 id="account-modal-title" className="text-xl font-extrabold text-[var(--mw-ink)]">
              {auth.authenticated ? "계정 / 프라이버시 관리" : "Google 캘린더 동기화"}
            </h2>
            <p className="mt-1 text-xs text-[var(--mw-muted)]">
              계산기와 로컬 요리가계부는 로그인 없이도 100% 이용 가능합니다.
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

        {/* Privacy-First Security Promise */}
        <div className="mt-4 space-y-2 rounded-2xl bg-emerald-50/80 p-4 text-xs text-emerald-950">
          <div className="flex items-center gap-1.5 font-extrabold text-[var(--mw-brand)]">
            <ShieldCheck className="h-4 w-4" />
            밀위키 개인정보 최소보관 설계
          </div>
          <ul className="space-y-1 leading-relaxed text-emerald-900">
            <li>
              • Google 로그인 시 표시 이름, 프로필 사진, <strong>마스킹된 이메일(예: ab***@gmail.com)</strong>만
              계정 확인용으로 저장합니다.
            </li>
            <li>
              • <strong>원문 이메일, Google 고유 ID, OAuth 토큰은 DB에 저장하지 않으며</strong>,
              계정 식별자는 HMAC-SHA256 단방향 해시로 보호됩니다.
            </li>
            <li>
              • 원하시면 언제든 클릭 한 번으로 모든 데이터를 영구 삭제할 수 있습니다.
            </li>
          </ul>
        </div>

        {!auth.authenticated ? (
          <div className="mt-5 space-y-3">
            {auth.google_oauth_enabled ? (
              <a
                href="/api/auth/google/start"
                className="mw-btn-primary w-full no-underline"
              >
                <LogIn className="h-4 w-4" /> Google 계정으로 캘린더 동기화하기
              </a>
            ) : (
              <div className="rounded-xl bg-[var(--mw-wash)] p-3.5 text-xs text-[var(--mw-body)]">
                <p className="font-bold text-[var(--mw-ink)]">
                  <Lock className="mr-1 inline h-3.5 w-3.5" />
                  서버에 Google OAuth 키가 아직 등록되지 않았습니다.
                </p>
                <p className="mt-1 text-[var(--mw-muted)]">
                  관리자가 `.env`에 `GOOGLE_CLIENT_ID`와 `GOOGLE_CLIENT_SECRET`을 설정하면 즉시
                  활성화됩니다. 그 전에도 비로그인 로컬 요리가계부는 정상 이용 가능합니다.
                </p>
              </div>
            )}
          </div>
        ) : (
          <div className="mt-5 space-y-4">
            <div
              data-clarity-mask="true"
              className="flex items-center gap-3 rounded-2xl bg-[var(--mw-wash-2)] p-3.5"
            >
              {auth.avatar_url ? (
                <img
                  src={auth.avatar_url}
                  alt=""
                  referrerPolicy="no-referrer"
                  className="h-11 w-11 rounded-full object-cover"
                />
              ) : (
                <div className="grid h-11 w-11 place-items-center rounded-full bg-[var(--mw-brand)] text-sm font-extrabold text-white">
                  {(auth.nickname || "M").slice(0, 1)}
                </div>
              )}
              <div className="min-w-0">
                <p className="truncate text-sm font-extrabold text-[var(--mw-ink)]">
                  {auth.nickname || "밀위키 셰프"}
                </p>
                {auth.email_masked && (
                  <p className="truncate text-xs text-[var(--mw-muted)]">
                    연결 계정: {auth.email_masked}
                  </p>
                )}
              </div>
            </div>
            <form onSubmit={(e) => void handleSave(e)} className="space-y-3">
              <div>
                <label className="mb-1 block text-xs font-bold text-[var(--mw-body)]">
                  표시 닉네임 (실명 불필요)
                </label>
                <input
                  type="text"
                  maxLength={24}
                  value={nickname}
                  onChange={(e) => setNickname(e.target.value)}
                  className="mw-input"
                  data-clarity-mask="true"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-bold text-[var(--mw-body)]">
                  월 식비 목표 예산 (원)
                </label>
                <input
                  type="number"
                  min={30000}
                  max={5000000}
                  step={10000}
                  value={monthlyBudget}
                  onChange={(e) => setMonthlyBudget(Number(e.target.value))}
                  className="mw-input"
                />
              </div>

              {error && (
                <p className="text-xs font-semibold text-[var(--mw-danger)]">{error}</p>
              )}

              <button type="submit" disabled={saving} className="mw-btn-primary w-full">
                {saved ? (
                  <>
                    <Check className="h-4 w-4" /> 저장되었습니다
                  </>
                ) : saving ? (
                  "저장 중..."
                ) : (
                  "설정 저장"
                )}
              </button>
            </form>

            <div className="flex items-center justify-between border-t border-[var(--mw-line)] pt-4">
              <button
                type="button"
                onClick={() => void onLogout()}
                className="mw-btn-soft text-xs"
              >
                <LogOut className="h-3.5 w-3.5" /> 로그아웃
              </button>

              {!confirmDelete ? (
                <button
                  type="button"
                  onClick={() => setConfirmDelete(true)}
                  className="inline-flex items-center gap-1 rounded-lg px-3 py-2 text-xs font-bold text-[var(--mw-danger)] hover:bg-[var(--mw-danger-soft)]"
                >
                  <Trash2 className="h-3.5 w-3.5" /> 내 데이터 영구 삭제
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => void onDeleteAccount()}
                  className="inline-flex items-center gap-1 rounded-lg bg-[var(--mw-danger)] px-3 py-2 text-xs font-bold text-white"
                >
                  <AlertTriangle className="h-3.5 w-3.5" /> 정말 영구 삭제하기
                </button>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
