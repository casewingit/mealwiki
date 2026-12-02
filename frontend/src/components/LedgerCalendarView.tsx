import { useMemo, useState } from "react";
import {
  Bookmark,
  CalendarDays,
  ChevronLeft,
  ChevronRight,
  Cloud,
  CloudOff,
  Play,
  Plus,
  ShieldCheck,
  Trash2,
  Upload,
} from "lucide-react";
import type {
  AuthUserView,
  CookMode,
  CreateLedgerEntryInput,
  LedgerEntry,
  MealSlot,
  MenuDef,
  SavedPlan,
} from "../types";
import {
  cookModeLabel,
  formatKrw,
  mealSlotLabel,
  savingsMetaphor,
  todayIso,
} from "../utils/format";

interface LedgerCalendarViewProps {
  auth: AuthUserView;
  month: string;
  onChangeMonth: (month: string) => void;
  monthlyBudget: number;
  onUpdateMonthlyBudget: (budget: number) => void;
  entries: LedgerEntry[];
  savedPlans: SavedPlan[];
  menus: MenuDef[];
  localCountForSync: number;
  onAddEntry: (entry: CreateLedgerEntryInput) => Promise<void>;
  onDeleteEntry: (id: string) => Promise<void>;
  onImportLocalToCloud: () => Promise<void>;
  onLoadSavedPlan: (plan: SavedPlan) => void;
  onDeleteSavedPlan: (id: string) => void;
  onOpenAccount: () => void;
}

function shiftMonth(month: string, delta: number): string {
  const [y, m] = month.split("-").map(Number);
  const d = new Date(y, m - 1 + delta, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

export function LedgerCalendarView({
  auth,
  month,
  onChangeMonth,
  monthlyBudget,
  onUpdateMonthlyBudget,
  entries,
  savedPlans,
  menus,
  localCountForSync,
  onAddEntry,
  onDeleteEntry,
  onImportLocalToCloud,
  onLoadSavedPlan,
  onDeleteSavedPlan,
  onOpenAccount,
}: LedgerCalendarViewProps) {
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [editingBudget, setEditingBudget] = useState(false);
  const [budgetDraft, setBudgetDraft] = useState(String(monthlyBudget));

  // Quick entry form state
  const [entryDate, setEntryDate] = useState(todayIso());
  const [mealSlot, setMealSlot] = useState<MealSlot>("prep");
  const [mode, setMode] = useState<CookMode>("mealprep");
  const [selectedMenuId, setSelectedMenuId] = useState<string>("");
  const [title, setTitle] = useState("");
  const [servings, setServings] = useState(3);
  const [spentKrw, setSpentKrw] = useState(12000);
  const [savedKrw, setSavedKrw] = useState(21000);
  const [note, setNote] = useState("");
  const [submitting, setSubmitting] = useState(false);

  const monthEntries = useMemo(
    () => entries.filter((e) => e.entry_date.startsWith(month)),
    [entries, month],
  );

  const totalSpent = monthEntries.reduce((sum, e) => sum + e.spent_krw, 0);
  const totalSaved = monthEntries.reduce((sum, e) => sum + e.saved_krw, 0);
  const totalMeals = monthEntries.reduce((sum, e) => sum + e.servings, 0);
  const budgetPct = Math.min(100, Math.round((totalSpent / Math.max(1, monthlyBudget)) * 100));
  const overBudget = totalSpent > monthlyBudget;

  // Build calendar grid for `month` (YYYY-MM)
  const calendarDays = useMemo(() => {
    const [y, m] = month.split("-").map(Number);
    const firstDow = new Date(y, m - 1, 1).getDay(); // 0=Sun
    const daysInMonth = new Date(y, m, 0).getDate();
    const cells: Array<{ iso: string; day: number } | null> = [];
    for (let i = 0; i < firstDow; i++) cells.push(null);
    for (let d = 1; d <= daysInMonth; d++) {
      cells.push({
        iso: `${month}-${String(d).padStart(2, "0")}`,
        day: d,
      });
    }
    return cells;
  }, [month]);

  const entriesByDate = useMemo(() => {
    const map = new Map<string, LedgerEntry[]>();
    for (const e of monthEntries) {
      const list = map.get(e.entry_date) ?? [];
      list.push(e);
      map.set(e.entry_date, list);
    }
    return map;
  }, [monthEntries]);

  const visibleEntries = selectedDate
    ? monthEntries.filter((e) => e.entry_date === selectedDate)
    : monthEntries;

  function handleQuickPickMenu(menuId: string) {
    setSelectedMenuId(menuId);
    const found = menus.find((m) => m.id === menuId);
    if (!found) return;
    setTitle(found.name);
    const estDiy = Math.round(found.mealkit.price / found.mealkit.servings * 0.55) * servings;
    const estDelivery = found.delivery_price_per_serving * servings;
    setSpentKrw(estDiy);
    setSavedKrw(Math.max(0, estDelivery - estDiy));
  }

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!title.trim()) return;
    setSubmitting(true);
    try {
      await onAddEntry({
        entry_date: entryDate,
        meal_slot: mealSlot,
        title: title.trim(),
        menu_id: selectedMenuId || null,
        mode,
        servings: Math.max(1, Math.min(40, servings)),
        spent_krw: Math.max(0, spentKrw),
        saved_krw: savedKrw,
        note: note.trim(),
      });
      setTitle("");
      setSelectedMenuId("");
      setNote("");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="space-y-6">
      {/* Mode / Privacy Banner */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-[var(--mw-line)] bg-[var(--mw-wash-2)] px-4 py-3.5">
        <div className="flex items-center gap-2.5 text-xs sm:text-sm">
          {auth.authenticated ? (
            <>
              <Cloud className="h-4 w-4 shrink-0 text-[var(--mw-brand)]" />
              <span className="text-[var(--mw-body)]">
                <strong data-clarity-mask="true" className="text-[var(--mw-ink)]">
                  {auth.nickname || "밀위키 셰프"}
                </strong>
                님의 요리가계부가 클라우드에 안전하게 동기화 중입니다{" "}
                <span data-clarity-mask="true" className="text-[var(--mw-muted)]">
                  ({auth.email_masked ? `${auth.email_masked} / ` : ""}원문 이메일 미보관 / 비식별 키 보호)
                </span>
              </span>
            </>
          ) : (
            <>
              <CloudOff className="h-4 w-4 shrink-0 text-[var(--mw-muted)]" />
              <span className="text-[var(--mw-body)]">
                <strong className="text-[var(--mw-ink)]">비로그인 로컬 모드</strong> — 지금 바로
                기록 가능하며, Google 로그인 시 폰, PC 간 캘린더를 자동 동기화할 수 있어요.
              </span>
            </>
          )}
        </div>

        <div className="flex items-center gap-2">
          {auth.authenticated && localCountForSync > 0 && (
            <button
              type="button"
              onClick={() => void onImportLocalToCloud()}
              className="mw-btn-primary min-h-[34px] px-3 text-xs"
            >
              <Upload className="h-3.5 w-3.5" /> 이 기기의 기록 {localCountForSync}건 가져오기
            </button>
          )}
          {!auth.authenticated && (
            <button type="button" onClick={onOpenAccount} className="mw-btn-primary min-h-[34px] px-3 text-xs">
              <ShieldCheck className="h-3.5 w-3.5" /> Google 동기화 설정
            </button>
          )}
        </div>
      </div>

      {/* Monthly Defense Dashboard */}
      <section className="grid gap-4 md:grid-cols-3">
        <div className="rounded-3xl bg-[#191F28] p-5 text-white md:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  onChangeMonth(shiftMonth(month, -1));
                  setSelectedDate(null);
                }}
                className="grid h-8 w-8 place-items-center rounded-lg bg-white/10 hover:bg-white/20"
                aria-label="이전 달"
              >
                <ChevronLeft className="h-4 w-4" />
              </button>
              <h1 className="tabular-nums text-lg font-extrabold">{month} 요리가계부</h1>
              <button
                type="button"
                onClick={() => {
                  onChangeMonth(shiftMonth(month, 1));
                  setSelectedDate(null);
                }}
                className="grid h-8 w-8 place-items-center rounded-lg bg-white/10 hover:bg-white/20"
                aria-label="다음 달"
              >
                <ChevronRight className="h-4 w-4" />
              </button>
            </div>

            {editingBudget ? (
              <div className="flex items-center gap-1.5">
                <input
                  type="number"
                  step={10000}
                  min={30000}
                  max={5000000}
                  value={budgetDraft}
                  onChange={(e) => setBudgetDraft(e.target.value)}
                  className="w-28 rounded-lg bg-white px-2.5 py-1 text-xs font-bold text-[var(--mw-ink)]"
                />
                <button
                  type="button"
                  onClick={() => {
                    const n = Number(budgetDraft);
                    if (Number.isFinite(n) && n >= 30000) {
                      onUpdateMonthlyBudget(n);
                    }
                    setEditingBudget(false);
                  }}
                  className="rounded-lg bg-[var(--mw-brand)] px-2.5 py-1 text-xs font-bold text-white"
                >
                  저장
                </button>
              </div>
            ) : (
              <button
                type="button"
                onClick={() => {
                  setBudgetDraft(String(monthlyBudget));
                  setEditingBudget(true);
                }}
                className="text-xs font-semibold text-slate-300 underline hover:text-white"
              >
                월 예산 {formatKrw(monthlyBudget)} 수정
              </button>
            )}
          </div>

          <div className="mt-5 flex flex-wrap items-end justify-between gap-2">
            <div>
              <span className="text-xs text-slate-300">이번 달 총 식비 지출</span>
              <div className="tabular-nums text-3xl font-extrabold">{formatKrw(totalSpent)}</div>
            </div>
            <div className="text-right text-xs text-slate-300">
              <div>기록된 식사 {totalMeals}끼</div>
              <div className={overBudget ? "font-bold text-rose-300" : "font-bold text-emerald-300"}>
                {overBudget
                  ? `예산 ${formatKrw(totalSpent - monthlyBudget)} 초과`
                  : `예산 ${formatKrw(monthlyBudget - totalSpent)} 남음`}
              </div>
            </div>
          </div>

          <div className="mt-3 h-2.5 w-full overflow-hidden rounded-full bg-white/15">
            <div
              className={`h-full rounded-full transition-all ${
                overBudget ? "bg-rose-400" : "bg-emerald-400"
              }`}
              style={{ width: `${budgetPct}%` }}
            />
          </div>
        </div>

        {/* Savings Defense Trophy Card */}
        <div className="flex flex-col justify-between rounded-3xl border border-emerald-900/10 bg-[var(--mw-brand-soft)] p-5">
          <div>
            <span className="rounded-full bg-white px-2.5 py-1 text-[11px] font-extrabold text-[var(--mw-brand)]">
              이번 달 식비 방어 리포트
            </span>
            <p className="mt-3 text-xs font-bold text-[var(--mw-body)]">
              배달, 외식 대신 직접 해결해 아낀 금액
            </p>
            <div className="mt-1 tabular-nums text-3xl font-extrabold text-[var(--mw-brand)]">
              {formatKrw(Math.max(0, totalSaved))}
            </div>
          </div>
          <p className="mt-4 rounded-xl bg-white/80 px-3.5 py-2 text-xs font-extrabold text-[var(--mw-ink)]">
            🛡️ {savingsMetaphor(totalSaved)}
          </p>
        </div>
      </section>

      {/* Main Split: Calendar + Quick Add Form */}
      <section className="grid gap-5 lg:grid-cols-12">
        {/* Calendar */}
        <div className="mw-card p-5 lg:col-span-7">
          <div className="mb-3 flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-base font-extrabold text-[var(--mw-ink)]">
              <CalendarDays className="h-4 w-4 text-[var(--mw-brand)]" />
              식단 캘린더
            </h2>
            {selectedDate && (
              <button
                type="button"
                onClick={() => setSelectedDate(null)}
                className="text-xs font-bold text-[var(--mw-brand)] underline"
              >
                {selectedDate} 필터 해제 (전체 보기)
              </button>
            )}
          </div>

          <div className="grid grid-cols-7 gap-1 text-center text-[11px] font-bold text-[var(--mw-muted)]">
            {["일", "월", "화", "수", "목", "금", "토"].map((d) => (
              <div key={d} className="py-1">
                {d}
              </div>
            ))}
          </div>

          <div className="mt-1 grid grid-cols-7 gap-1">
            {calendarDays.map((cell, idx) => {
              if (!cell) return <div key={`empty-${idx}`} className="h-14 rounded-xl" />;
              const dayEntries = entriesByDate.get(cell.iso) ?? [];
              const daySpent = dayEntries.reduce((s, e) => s + e.spent_krw, 0);
              const isSelected = selectedDate === cell.iso;
              const isToday = cell.iso === todayIso();

              return (
                <button
                  key={cell.iso}
                  type="button"
                  onClick={() => {
                    setSelectedDate(isSelected ? null : cell.iso);
                    setEntryDate(cell.iso);
                  }}
                  className={`flex h-16 flex-col items-start justify-between rounded-xl border p-1.5 text-left transition ${
                    isSelected
                      ? "border-[var(--mw-brand)] bg-[var(--mw-brand-soft)]"
                      : isToday
                        ? "border-slate-300 bg-slate-50"
                        : "border-transparent bg-[var(--mw-wash-2)] hover:border-slate-200"
                  }`}
                >
                  <span
                    className={`text-xs font-bold ${
                      isToday ? "text-[var(--mw-brand)]" : "text-[var(--mw-ink)]"
                    }`}
                  >
                    {cell.day}
                  </span>
                  {dayEntries.length > 0 && (
                    <div className="w-full">
                      <div className="flex gap-1">
                        {dayEntries.slice(0, 3).map((e) => (
                          <span
                            key={e.id}
                            className={`h-1.5 w-1.5 rounded-full ${
                              e.mode === "mealprep"
                                ? "bg-emerald-600"
                                : e.mode === "mealkit"
                                  ? "bg-amber-500"
                                  : e.mode === "homecook"
                                    ? "bg-sky-500"
                                    : "bg-slate-400"
                            }`}
                          />
                        ))}
                      </div>
                      <span className="block truncate tabular-nums text-[10px] font-bold text-[var(--mw-body)]">
                        {(daySpent / 1000).toFixed(daySpent >= 10000 ? 0 : 1)}k
                      </span>
                    </div>
                  )}
                </button>
              );
            })}
          </div>

          <div className="mt-3 flex flex-wrap gap-3 text-[11px] font-semibold text-[var(--mw-muted)]">
            <span className="inline-flex items-center gap-1">
              <span className="h-2 w-2 rounded-full bg-emerald-600" /> 밀프랩
            </span>
            <span className="inline-flex items-center gap-1">
              <span className="h-2 w-2 rounded-full bg-amber-500" /> 밀키트
            </span>
            <span className="inline-flex items-center gap-1">
              <span className="h-2 w-2 rounded-full bg-sky-500" /> 집밥
            </span>
            <span className="inline-flex items-center gap-1">
              <span className="h-2 w-2 rounded-full bg-slate-400" /> 외식, 배달
            </span>
          </div>
        </div>

        {/* Quick 10-second Add Entry Form */}
        <form onSubmit={(e) => void handleSubmit(e)} className="mw-surface space-y-3.5 p-5 lg:col-span-5">
          <h2 className="text-base font-extrabold text-[var(--mw-ink)]">10초 식단, 지출 기록</h2>

          <div className="grid grid-cols-2 gap-2.5">
            <div>
              <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">날짜</label>
              <input
                type="date"
                value={entryDate}
                onChange={(e) => setEntryDate(e.target.value)}
                className="mw-input min-h-[40px] py-1.5 text-xs"
                required
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">구분</label>
              <select
                value={mealSlot}
                onChange={(e) => setMealSlot(e.target.value as MealSlot)}
                className="mw-input min-h-[40px] py-1.5 text-xs"
              >
                <option value="prep">밀프랩 소분</option>
                <option value="breakfast">아침</option>
                <option value="lunch">점심</option>
                <option value="dinner">저녁</option>
              </select>
            </div>
          </div>

          <div>
            <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">
              밀위키 메뉴에서 빠른 입력 (선택)
            </label>
            <select
              value={selectedMenuId}
              onChange={(e) => handleQuickPickMenu(e.target.value)}
              className="mw-input min-h-[40px] py-1.5 text-xs"
            >
              <option value="">직접 입력하기</option>
              {menus.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">메뉴 이름</label>
            <input
              type="text"
              maxLength={80}
              required
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="예: 닭가슴살 덮밥 5끼 밀프랩"
              className="mw-input min-h-[40px] py-1.5 text-sm"
            />
          </div>

          <div className="grid grid-cols-2 gap-2.5">
            <div>
              <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">방식</label>
              <select
                value={mode}
                onChange={(e) => setMode(e.target.value as CookMode)}
                className="mw-input min-h-[40px] py-1.5 text-xs"
              >
                <option value="mealprep">직접 밀프랩</option>
                <option value="mealkit">밀키트</option>
                <option value="homecook">일반 집밥</option>
                <option value="eatout">외식, 배달</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">끼니 수</label>
              <input
                type="number"
                min={1}
                max={40}
                value={servings}
                onChange={(e) => setServings(Number(e.target.value))}
                className="mw-input min-h-[40px] py-1.5 text-sm"
              />
            </div>
          </div>

          <div className="grid grid-cols-2 gap-2.5">
            <div>
              <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">
                지출 금액 (원)
              </label>
              <input
                type="number"
                min={0}
                max={1000000}
                step={500}
                value={spentKrw}
                onChange={(e) => setSpentKrw(Number(e.target.value))}
                className="mw-input min-h-[40px] py-1.5 text-sm"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">
                배달 대비 절약 (원)
              </label>
              <input
                type="number"
                min={0}
                max={1000000}
                step={500}
                value={savedKrw}
                onChange={(e) => setSavedKrw(Number(e.target.value))}
                className="mw-input min-h-[40px] py-1.5 text-sm"
              />
            </div>
          </div>

          <div data-clarity-mask="true">
            <label className="mb-1 block text-xs font-bold text-[var(--mw-muted)]">메모 (선택)</label>
            <input
              type="text"
              maxLength={200}
              value={note}
              onChange={(e) => setNote(e.target.value)}
              placeholder="예: 양파 반 개 남아서 내일 계란장 예정"
              className="mw-input min-h-[40px] py-1.5 text-xs"
            />
          </div>

          <button type="submit" disabled={submitting} className="mw-btn-primary w-full">
            <Plus className="h-4 w-4" />
            {submitting ? "저장 중..." : "요리가계부에 기록하기"}
          </button>
        </form>
      </section>

      {/* Ledger Entries List */}
      <section className="mw-card p-5">
        <h2 className="text-base font-extrabold text-[var(--mw-ink)]">
          {selectedDate ? `${selectedDate} 기록` : `${month} 전체 기록 (${visibleEntries.length}건)`}
        </h2>

        {visibleEntries.length === 0 ? (
          <p className="mt-4 rounded-xl bg-[var(--mw-wash-2)] p-6 text-center text-sm text-[var(--mw-muted)]">
            아직 기록이 없습니다. 계산기에서 “요리가계부에 기록”을 누르거나 오른쪽 폼으로 첫 기록을
            남겨보세요!
          </p>
        ) : (
          <ul className="mt-3 divide-y divide-[var(--mw-line)]">
            {visibleEntries.map((entry) => (
              <li
                key={entry.id}
                className="flex flex-wrap items-center justify-between gap-3 py-3"
              >
                <div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="tabular-nums text-xs font-bold text-[var(--mw-muted)]">
                      {entry.entry_date}
                    </span>
                    <span className="rounded bg-[var(--mw-wash)] px-1.5 py-0.5 text-[11px] font-bold text-[var(--mw-body)]">
                      {mealSlotLabel(entry.meal_slot)}
                    </span>
                    <span className="rounded bg-[var(--mw-brand-soft)] px-1.5 py-0.5 text-[11px] font-bold text-[var(--mw-brand)]">
                      {cookModeLabel(entry.mode)}
                    </span>
                    <strong className="text-sm text-[var(--mw-ink)]">{entry.title}</strong>
                    <span className="text-xs text-[var(--mw-muted)]">({entry.servings}끼)</span>
                  </div>
                  {entry.note && (
                    <p data-clarity-mask="true" className="mt-1 text-xs text-[var(--mw-muted)]">
                      {entry.note}
                    </p>
                  )}
                </div>

                <div className="flex items-center gap-3">
                  <div className="text-right">
                    <div className="tabular-nums text-sm font-extrabold text-[var(--mw-ink)]">
                      {formatKrw(entry.spent_krw)}
                    </div>
                    {entry.saved_krw > 0 && (
                      <div className="tabular-nums text-[11px] font-bold text-[var(--mw-brand)]">
                        +{formatKrw(entry.saved_krw)} 절약
                      </div>
                    )}
                  </div>
                  <button
                    type="button"
                    onClick={() => void onDeleteEntry(entry.id)}
                    className="grid h-8 w-8 place-items-center rounded-lg text-[var(--mw-muted)] hover:bg-[var(--mw-danger-soft)] hover:text-[var(--mw-danger)]"
                    aria-label="기록 삭제"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </section>

      {/* Saved Weekly Meal Plans */}
      {savedPlans.length > 0 && (
        <section className="mw-card p-5">
          <h2 className="flex items-center gap-2 text-base font-extrabold text-[var(--mw-ink)]">
            <Bookmark className="h-4 w-4 text-[var(--mw-brand)]" />
            저장해 둔 나의 밀프랩 플랜 ({savedPlans.length})
          </h2>
          <div className="mt-3 grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {savedPlans.map((plan) => (
              <div
                key={plan.id}
                className="flex flex-col justify-between rounded-2xl bg-[var(--mw-wash-2)] p-4"
              >
                <div>
                  <p className="font-extrabold text-[var(--mw-ink)]">{plan.title}</p>
                  <p className="mt-1 text-xs text-[var(--mw-muted)]">
                    {plan.people}인 / 예산 {formatKrw(plan.budget_krw)} / 메뉴 {plan.items.length}종
                  </p>
                </div>
                <div className="mt-3 flex items-center justify-between gap-2">
                  <button
                    type="button"
                    onClick={() => onLoadSavedPlan(plan)}
                    className="mw-btn-primary min-h-[34px] flex-1 px-3 text-xs"
                  >
                    <Play className="h-3.5 w-3.5" /> 계산기로 열기
                  </button>
                  <button
                    type="button"
                    onClick={() => onDeleteSavedPlan(plan.id)}
                    className="grid h-8 w-8 place-items-center rounded-lg text-[var(--mw-muted)] hover:bg-[var(--mw-danger-soft)] hover:text-[var(--mw-danger)]"
                    aria-label="플랜 삭제"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
