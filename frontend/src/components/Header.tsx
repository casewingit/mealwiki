import { CalendarDays, Calculator, BookOpen, ShieldCheck, LogIn, User } from "lucide-react";
import type { AuthUserView } from "../types";

export type ActiveTab = "calculator" | "ledger" | "menus";

interface HeaderProps {
  activeTab: ActiveTab;
  onSelectTab: (tab: ActiveTab) => void;
  auth: AuthUserView;
  onOpenAccount: () => void;
  onOpenPrivacy: () => void;
}

export function Header({
  activeTab,
  onSelectTab,
  auth,
  onOpenAccount,
  onOpenPrivacy,
}: HeaderProps) {
  return (
    <header className="sticky top-0 z-30 border-b border-[var(--mw-line)] bg-white/95 backdrop-blur">
      <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-3 px-4 py-3 sm:px-6">
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => onSelectTab("calculator")}
            className="flex items-center gap-2.5 text-left"
          >
            <span className="grid h-9 w-9 place-items-center rounded-xl bg-[var(--mw-brand)] text-sm font-extrabold text-white">
              MW
            </span>
            <span>
              <span className="block text-[17px] font-extrabold leading-tight text-[var(--mw-ink)]">
                밀위키 <span className="font-semibold text-[var(--mw-brand)]">MealWiki</span>
              </span>
              <span className="hidden text-xs text-[var(--mw-muted)] sm:block">
                밀프랩 계산기 · 밀키트 비교 · 요리가계부
              </span>
            </span>
          </button>
        </div>

        <nav
          aria-label="주요 메뉴"
          className="order-3 flex w-full items-center gap-1 rounded-xl bg-[var(--mw-wash)] p-1 sm:order-2 sm:w-auto"
        >
          <TabButton
            active={activeTab === "calculator"}
            onClick={() => onSelectTab("calculator")}
            icon={<Calculator className="h-4 w-4" />}
            label="밀프랩 계산기"
          />
          <TabButton
            active={activeTab === "ledger"}
            onClick={() => onSelectTab("ledger")}
            icon={<CalendarDays className="h-4 w-4" />}
            label="요리가계부"
          />
          <TabButton
            active={activeTab === "menus"}
            onClick={() => onSelectTab("menus")}
            icon={<BookOpen className="h-4 w-4" />}
            label="메뉴 도감"
          />
        </nav>

        <div className="order-2 flex items-center gap-2 sm:order-3">
          <button
            type="button"
            onClick={onOpenPrivacy}
            title="보안 · 개인정보 보호 원칙"
            className="hidden items-center gap-1 rounded-lg px-2.5 py-2 text-xs font-semibold text-[var(--mw-muted)] hover:bg-[var(--mw-wash)] hover:text-[var(--mw-ink)] md:inline-flex"
          >
            <ShieldCheck className="h-4 w-4 text-[var(--mw-brand)]" />
            개인정보 최소보관
          </button>

          {auth.authenticated ? (
            <button
              type="button"
              onClick={onOpenAccount}
              className="inline-flex items-center gap-2 rounded-xl bg-[var(--mw-brand-soft)] px-3 py-1.5 text-xs font-bold text-[var(--mw-brand)] hover:bg-emerald-100"
            >
              {auth.avatar_url ? (
                <img
                  src={auth.avatar_url}
                  alt=""
                  referrerPolicy="no-referrer"
                  className="h-5 w-5 rounded-full object-cover"
                />
              ) : (
                <User className="h-3.5 w-3.5" />
              )}
              <span data-clarity-mask="true">{auth.nickname || "밀위키 셰프"}</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={onOpenAccount}
              className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--mw-wash)] px-3 py-2 text-xs font-bold text-[var(--mw-ink)] hover:bg-slate-200"
            >
              <LogIn className="h-3.5 w-3.5" />
              Google 동기화
            </button>
          )}
        </div>
      </div>
    </header>
  );
}

function TabButton({
  active,
  onClick,
  icon,
  label,
}: {
  active: boolean;
  onClick: () => void;
  icon: React.ReactNode;
  label: string;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      className={`flex flex-1 items-center justify-center gap-1.5 rounded-lg px-3 py-2 text-xs font-bold transition sm:flex-none sm:text-[13.5px] ${
        active
          ? "bg-white text-[var(--mw-ink)] shadow-xs"
          : "text-[var(--mw-muted)] hover:text-[var(--mw-ink)]"
      }`}
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}
