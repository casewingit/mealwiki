import { ShieldCheck, X } from "lucide-react";

interface PolicyModalProps {
  open: boolean;
  onClose: () => void;
  disclosure: string;
}

export function PolicyModal({ open, onClose, disclosure }: PolicyModalProps) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 grid place-items-center bg-slate-900/50 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="policy-modal-title"
    >
      <div className="max-h-[85dvh] w-full max-w-2xl overflow-y-auto rounded-3xl bg-white p-6 shadow-2xl sm:p-7">
        <div className="flex items-start justify-between gap-3">
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-5 w-5 text-[var(--mw-brand)]" />
            <h2 id="policy-modal-title" className="text-xl font-extrabold text-[var(--mw-ink)]">
              밀위키 보안 / 개인정보처리방침 / 제휴 고지
            </h2>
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

        <div className="mt-5 space-y-5 text-sm leading-relaxed text-[var(--mw-body)]">
          <section>
            <h3 className="font-extrabold text-[var(--mw-ink)]">
              1. 개인정보 최소 수집 및 비식별 보호 원칙
            </h3>
            <ul className="mt-2 list-disc space-y-1 pl-5 text-xs sm:text-sm">
              <li>
                밀프랩 계산기, 밀키트 비교, 장보기 체크리스트, 로컬 요리가계부는{" "}
                <strong>회원가입이나 로그인 없이</strong> 브라우저 내(localStorage)에서 바로 이용할
                수 있습니다.
              </li>
              <li>
                기기 간 동기화를 위해 Google 로그인을 선택할 경우 <code>openid email profile</code>{" "}
                권한을 통해 표시 이름, 프로필 사진, <strong>마스킹된 이메일(예: ab***@gmail.com)</strong>만
                계정 확인용으로 보관하며, <strong>원문 이메일, Google 고유 ID, OAuth 토큰은 서버 DB에 저장하지 않습니다.</strong>
              </li>
              <li>
                계정 식별 키는 서버 전용 비밀키로 단방향 암호화(HMAC-SHA256)하여 보관하며, 계정
                설정에서 클릭 한 번으로 모든 데이터를 즉시 영구 삭제할 수 있습니다.
              </li>
              <li>
                세션 쿠키는 <code>HttpOnly; SameSite=Lax; Secure</code>로 보호되며, DB에는 세션
                토큰의 SHA-256 해시만 보관합니다.
              </li>
            </ul>
          </section>

          <section>
            <h3 className="font-extrabold text-[var(--mw-ink)]">2. 지인 공유 링크 데이터 범위</h3>
            <p className="mt-1.5 text-xs sm:text-sm">
              카카오톡, 링크 공유 기능을 사용할 때 생성되는 스냅샷(<code>/share/...</code>)에는
              선택한 메뉴, 예산, 장보기 환산 결과만 포함되며, 계정 정보나 개인 요리가계부는 포함되지
              않습니다. 공유 링크는 생성 후 30일이 지나면 자동 만료, 삭제됩니다.
            </p>
          </section>

          <section>
            <h3 className="font-extrabold text-[var(--mw-ink)]">
              3. 서비스 품질 개선을 위한 익명 통계 (GA4 / Microsoft Clarity)
            </h3>
            <p className="mt-1.5 text-xs sm:text-sm">
              방문 현황과 계산기 사용성을 개선하기 위해 Google Analytics 4(GA4) 및 Microsoft
              Clarity를 활용할 수 있습니다. 개인 메모, 닉네임 입력 영역은 마스킹(
              <code>data-clarity-mask</code>) 처리되며, 개인을 특정할 수 있는 정보는 전송하지
              않습니다.
            </p>
          </section>

          <section>
            <h3 className="font-extrabold text-[var(--mw-ink)]">
              4. 쿠팡 파트너스 제휴 및 가격, 영양 정보 안내
            </h3>
            <p className="mt-1.5 text-xs sm:text-sm">
              <strong>{disclosure}</strong>
              <br />
              표시되는 식재료, 밀키트 가격은 기준일 참고가이며 실제 판매가는 쿠팡 상품 페이지를
              따릅니다. 칼로리, 단백질 수치는 식품안전나라 영양성분 DB 기준 참고치입니다.
            </p>
          </section>
        </div>
      </div>
    </div>
  );
}
