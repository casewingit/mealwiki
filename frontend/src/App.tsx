import { useEffect, useRef, useState } from "react";
import {
  calculateMealPlan,
  createLedgerEntry,
  createSavedPlan,
  deleteAccount,
  deleteLedgerEntry,
  deleteSavedPlan,
  fetchBootstrap,
  fetchLedger,
  fetchSavedPlans,
  fetchSharedPlan,
  importLocalLedger,
  logout,
  updateAccount,
} from "./api";
import type {
  AuthUserView,
  BootstrapResponse,
  CalculateResponse,
  CreateLedgerEntryInput,
  LedgerEntry,
  PlanItemInput,
  PresetDef,
  SavedPlan,
  SharedPlanSnapshot,
} from "./types";
import { initAnalytics, trackEvent, trackPageView } from "./utils/analytics";
import { currentMonthIso, todayIso } from "./utils/format";
import {
  clearLocalLedger,
  readDraft,
  readLocalLedger,
  readLocalMonthlyBudget,
  readLocalPlans,
  saveDraft,
  saveLocalLedger,
  saveLocalMonthlyBudget,
  saveLocalPlans,
} from "./utils/localStore";
import { AccountModal } from "./components/AccountModal";
import { CalculatorView } from "./components/CalculatorView";
import { Header, type ActiveTab } from "./components/Header";
import { LedgerCalendarView } from "./components/LedgerCalendarView";
import { MenuDirectoryView } from "./components/MenuDirectoryView";
import { PolicyModal } from "./components/PolicyModal";
import { ShareModal } from "./components/ShareModal";
import { SharedPlanView } from "./components/SharedPlanView";

const DEFAULT_ITEMS: PlanItemInput[] = [
  { menu_id: "chicken-rice-bowl", servings: 3 },
  { menu_id: "pasta-aglio-chicken", servings: 2 },
];

function parseRoute(pathname: string): {
  tab: ActiveTab;
  menuId: string | null;
  shareCode: string | null;
  openPrivacy: boolean;
} {
  if (pathname.startsWith("/share/")) {
    const code = pathname.slice("/share/".length).split("/")[0] || null;
    return { tab: "calculator", menuId: null, shareCode: code, openPrivacy: false };
  }
  if (pathname.startsWith("/menu/")) {
    const id = pathname.slice("/menu/".length).split("/")[0] || null;
    return { tab: "menus", menuId: id, shareCode: null, openPrivacy: false };
  }
  if (pathname === "/menus") {
    return { tab: "menus", menuId: null, shareCode: null, openPrivacy: false };
  }
  if (pathname === "/ledger") {
    return { tab: "ledger", menuId: null, shareCode: null, openPrivacy: false };
  }
  if (pathname === "/privacy" || pathname === "/about") {
    return { tab: "calculator", menuId: null, shareCode: null, openPrivacy: true };
  }
  return { tab: "calculator", menuId: null, shareCode: null, openPrivacy: false };
}

export default function App() {
  const initialRoute = parseRoute(window.location.pathname);
  const initialDraft = readDraft();

  const [bootstrap, setBootstrap] = useState<BootstrapResponse | null>(null);
  const [bootstrapError, setBootstrapError] = useState<string | null>(null);
  const [auth, setAuth] = useState<AuthUserView>({
    authenticated: false,
    google_oauth_enabled: false,
    nickname: null,
    avatar_url: null,
    email_masked: null,
    monthly_budget: null,
  });

  const [activeTab, setActiveTab] = useState<ActiveTab>(initialRoute.tab);
  const [focusedMenuId, setFocusedMenuId] = useState<string | null>(initialRoute.menuId);
  const [shareCode, setShareCode] = useState<string | null>(initialRoute.shareCode);
  const [sharedSnapshot, setSharedSnapshot] = useState<SharedPlanSnapshot | null>(null);
  const [shareLoadError, setShareLoadError] = useState<string | null>(null);

  // Calculator state
  const [people, setPeople] = useState<number>(initialDraft?.people ?? 1);
  const [budgetKrw, setBudgetKrw] = useState<number>(initialDraft?.budget_krw ?? 32_000);
  const [items, setItems] = useState<PlanItemInput[]>(initialDraft?.items ?? DEFAULT_ITEMS);
  const [ownedIds, setOwnedIds] = useState<string[]>(initialDraft?.owned_ingredient_ids ?? []);
  const [calculation, setCalculation] = useState<CalculateResponse | null>(null);
  const [calculating, setCalculating] = useState(false);
  const [calcError, setCalcError] = useState<string | null>(null);

  // Ledger & Saved Plans state
  const [month, setMonth] = useState<string>(currentMonthIso());
  const [localEntries, setLocalEntries] = useState<LedgerEntry[]>(() => readLocalLedger());
  const [cloudEntries, setCloudEntries] = useState<LedgerEntry[]>([]);
  const [localBudget, setLocalBudget] = useState<number>(() => readLocalMonthlyBudget());
  const [localPlans, setLocalPlans] = useState<SavedPlan[]>(() => readLocalPlans());
  const [cloudPlans, setCloudPlans] = useState<SavedPlan[]>([]);

  // Modals & Toasts
  const [shareModalOpen, setShareModalOpen] = useState(false);
  const [accountModalOpen, setAccountModalOpen] = useState(false);
  const [policyModalOpen, setPolicyModalOpen] = useState(initialRoute.openPrivacy);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimer = useRef<number | null>(null);

  function showToast(msg: string) {
    setToast(msg);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), 3200);
  }

  function navigate(path: string, tab: ActiveTab, menuId: string | null = null) {
    window.history.pushState({}, "", path);
    setShareCode(null);
    setSharedSnapshot(null);
    setActiveTab(tab);
    setFocusedMenuId(menuId);
    trackPageView(path);
    window.scrollTo({ top: 0, behavior: "smooth" });
  }

  // Handle browser back/forward
  useEffect(() => {
    const onPop = () => {
      const r = parseRoute(window.location.pathname);
      setActiveTab(r.tab);
      setFocusedMenuId(r.menuId);
      setShareCode(r.shareCode);
      setPolicyModalOpen(r.openPrivacy);
      trackPageView(window.location.pathname);
    };
    window.addEventListener("popstate", onPop);
    return () => window.removeEventListener("popstate", onPop);
  }, []);

  // Load bootstrap + initialize GA4 & Microsoft Clarity
  useEffect(() => {
    let cancelled = false;
    async function load() {
      try {
        const data = await fetchBootstrap();
        if (cancelled) return;
        setBootstrap(data);
        setAuth(data.auth);
        initAnalytics(data.analytics);

        const params = new URLSearchParams(window.location.search);
        if (params.get("login") === "ok") {
          showToast("Google 익명 동기화가 연결되었습니다!");
          window.history.replaceState({}, "", window.location.pathname);
        } else if (params.get("login_error")) {
          showToast("로그인을 완료하지 못했습니다. 로컬 모드로 바로 이용하실 수 있어요.");
          window.history.replaceState({}, "", window.location.pathname);
        }
      } catch (err) {
        if (!cancelled) {
          setBootstrapError(err instanceof Error ? err.message : "초기 데이터 로드 실패");
        }
      }
    }
    void load();
    return () => {
      cancelled = true;
    };
  }, []);

  // Load shared plan if viewing /share/{code}
  useEffect(() => {
    if (!shareCode) {
      setSharedSnapshot(null);
      setShareLoadError(null);
      return;
    }
    let cancelled = false;
    setShareLoadError(null);
    fetchSharedPlan(shareCode)
      .then((snap) => {
        if (!cancelled) setSharedSnapshot(snap);
      })
      .catch((err) => {
        if (!cancelled) {
          setShareLoadError(err instanceof Error ? err.message : "공유 플랜을 불러오지 못했습니다.");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [shareCode]);

  // Persist calculator draft to localStorage & calculate via backend API
  useEffect(() => {
    saveDraft({
      people,
      budget_krw: budgetKrw,
      items,
      owned_ingredient_ids: ownedIds,
    });

    if (!bootstrap || items.length === 0) return;
    let cancelled = false;
    const timer = window.setTimeout(async () => {
      setCalculating(true);
      setCalcError(null);
      try {
        const res = await calculateMealPlan({
          people,
          budget_krw: budgetKrw,
          items,
          owned_ingredient_ids: ownedIds,
        });
        if (!cancelled) {
          setCalculation(res);
          trackEvent("calculate_plan", {
            menu_count: items.length,
            total_servings: res.total_servings,
            budget_krw: budgetKrw,
            over_budget: res.budget_remaining < 0,
          });
        }
      } catch (err) {
        if (!cancelled) {
          setCalcError(err instanceof Error ? err.message : "계산 중 오류가 발생했습니다.");
        }
      } finally {
        if (!cancelled) setCalculating(false);
      }
    }, 120);

    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [bootstrap, people, budgetKrw, items, ownedIds]);

  // Load cloud ledger & saved plans when authenticated
  useEffect(() => {
    if (!auth.authenticated) {
      setCloudEntries([]);
      setCloudPlans([]);
      return;
    }
    let cancelled = false;
    fetchLedger(month)
      .then((res) => {
        if (!cancelled) setCloudEntries(res.entries);
      })
      .catch(() => {});
    fetchSavedPlans()
      .then((plans) => {
        if (!cancelled) setCloudPlans(plans);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [auth.authenticated, month]);

  const activeEntries = auth.authenticated ? cloudEntries : localEntries;
  const activePlans = auth.authenticated ? cloudPlans : localPlans;
  const activeMonthlyBudget = auth.authenticated
    ? auth.monthly_budget ?? 300_000
    : localBudget;

  function handleSelectTab(tab: ActiveTab) {
    if (tab === "calculator") navigate("/calculator", "calculator");
    else if (tab === "ledger") navigate("/ledger", "ledger");
    else navigate("/menus", "menus");
  }

  function handleApplyPreset(preset: PresetDef) {
    setPeople(preset.people);
    setBudgetKrw(preset.budget_krw);
    setItems(preset.items);
    setOwnedIds([]);
    trackEvent("select_preset", { preset_id: preset.id, budget_krw: preset.budget_krw });
    showToast(`"${preset.title}" 프리셋을 불러왔어요.`);
  }

  function handleToggleOwned(ingredientId: string) {
    setOwnedIds((prev) => {
      const exists = prev.includes(ingredientId);
      const next = exists ? prev.filter((id) => id !== ingredientId) : [...prev, ingredientId];
      trackEvent("toggle_owned_ingredient", { ingredient_id: ingredientId, owned: !exists });
      return next;
    });
  }

  async function handleAddLedgerEntry(entry: CreateLedgerEntryInput) {
    trackEvent("ledger_add_entry", { mode: entry.mode, meal_slot: entry.meal_slot });
    if (auth.authenticated) {
      const created = await createLedgerEntry(entry);
      if (created.entry_date.startsWith(month)) {
        setCloudEntries((prev) => [created, ...prev]);
      } else {
        setMonth(created.entry_date.slice(0, 7));
      }
      showToast("클라우드 요리가계부에 기록되었습니다.");
    } else {
      const created: LedgerEntry = {
        ...entry,
        id: `local-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
        created_at: new Date().toISOString(),
      };
      const next = [created, ...localEntries];
      setLocalEntries(next);
      saveLocalLedger(next);
      showToast("이 기기의 요리가계부에 기록되었습니다.");
    }
  }

  async function handleDeleteLedgerEntry(id: string) {
    if (auth.authenticated) {
      await deleteLedgerEntry(id);
      setCloudEntries((prev) => prev.filter((e) => e.id !== id));
    } else {
      const next = localEntries.filter((e) => e.id !== id);
      setLocalEntries(next);
      saveLocalLedger(next);
    }
  }

  async function handleSaveCalcToLedger(mode: "mealprep" | "mealkit") {
    if (!calculation) return;
    const names = calculation.mealkit_comparisons.map((c) => c.menu_name);
    const title =
      names.length === 1
        ? `${names[0]} ${calculation.total_servings}끼`
        : `${names[0]} 외 ${names.length - 1}종 (${calculation.total_servings}끼)`;
    const spent = mode === "mealprep" ? calculation.total_diy_cost : calculation.total_mealkit_cost;
    const saved = Math.max(0, calculation.total_delivery_cost - spent);

    await handleAddLedgerEntry({
      entry_date: todayIso(),
      meal_slot: mode === "mealprep" ? "prep" : "dinner",
      title,
      menu_id: calculation.mealkit_comparisons[0]?.menu_id ?? null,
      mode,
      servings: calculation.total_servings,
      spent_krw: spent,
      saved_krw: saved,
      note:
        mode === "mealprep"
          ? `직접 밀프랩 장보기 (1끼 ${calculation.diy_per_serving.toLocaleString()}원)`
          : `밀키트 구매 (1끼 ${calculation.mealkit_per_serving.toLocaleString()}원)`,
    });
  }

  async function handleSavePlan() {
    if (!calculation) return;
    const names = calculation.mealkit_comparisons.map((c) => c.menu_name);
    const title =
      names.length === 1
        ? `${names[0]} ${calculation.total_servings}끼`
        : `${names[0]} 외 ${names.length - 1}종 (${calculation.total_servings}끼)`;

    if (auth.authenticated) {
      try {
        const created = await createSavedPlan({
          title,
          budget_krw: budgetKrw,
          people,
          items,
          owned_ingredient_ids: ownedIds,
        });
        setCloudPlans((prev) => [created, ...prev]);
        showToast("플랜이 클라우드에 저장되었습니다.");
      } catch (err) {
        showToast(err instanceof Error ? err.message : "플랜 저장 실패");
      }
    } else {
      const created: SavedPlan = {
        id: `plan-${Date.now()}`,
        title,
        budget_krw: budgetKrw,
        people,
        items,
        owned_ingredient_ids: ownedIds,
        created_at: new Date().toISOString(),
      };
      const next = [created, ...localPlans];
      setLocalPlans(next);
      saveLocalPlans(next);
      showToast("플랜이 이 기기에 저장되었습니다 (요리가계부 탭에서 확인).");
    }
  }

  async function handleDeleteSavedPlan(id: string) {
    if (auth.authenticated) {
      await deleteSavedPlan(id);
      setCloudPlans((prev) => prev.filter((p) => p.id !== id));
    } else {
      const next = localPlans.filter((p) => p.id !== id);
      setLocalPlans(next);
      saveLocalPlans(next);
    }
  }

  function handleLoadSavedPlan(plan: SavedPlan) {
    setPeople(plan.people);
    setBudgetKrw(plan.budget_krw);
    setItems(plan.items);
    setOwnedIds(plan.owned_ingredient_ids);
    navigate("/calculator", "calculator");
    showToast(`"${plan.title}" 플랜을 불러왔어요.`);
  }

  async function handleImportLocalToCloud() {
    if (!auth.authenticated || localEntries.length === 0) return;
    const payload: CreateLedgerEntryInput[] = localEntries.map((e) => ({
      entry_date: e.entry_date,
      meal_slot: e.meal_slot,
      title: e.title,
      menu_id: e.menu_id,
      mode: e.mode,
      servings: e.servings,
      spent_krw: e.spent_krw,
      saved_krw: e.saved_krw,
      note: e.note,
    }));
    const res = await importLocalLedger(payload);
    clearLocalLedger();
    setLocalEntries([]);
    const refreshed = await fetchLedger(month);
    setCloudEntries(refreshed.entries);
    showToast(`로컬 기록 ${res.imported}건을 클라우드로 안전하게 병합했습니다.`);
  }

  async function handleUpdateMonthlyBudget(budget: number) {
    if (auth.authenticated) {
      const updated = await updateAccount({ monthly_budget: budget });
      setAuth(updated);
    } else {
      setLocalBudget(budget);
      saveLocalMonthlyBudget(budget);
    }
  }

  async function handleUpdateAccount(payload: { nickname: string; monthly_budget: number }) {
    const updated = await updateAccount(payload);
    setAuth(updated);
  }

  async function handleLogout() {
    await logout();
    setAuth((prev) => ({
      ...prev,
      authenticated: false,
      nickname: null,
      avatar_url: null,
      email_masked: null,
      monthly_budget: null,
    }));
    setAccountModalOpen(false);
    showToast("로그아웃되었습니다.");
  }

  async function handleDeleteAccount() {
    await deleteAccount();
    setAuth((prev) => ({
      ...prev,
      authenticated: false,
      nickname: null,
      avatar_url: null,
      email_masked: null,
      monthly_budget: null,
    }));
    setCloudEntries([]);
    setCloudPlans([]);
    setAccountModalOpen(false);
    showToast("계정과 클라우드 데이터가 영구 삭제되었습니다.");
  }

  return (
    <div className="flex min-h-dvh flex-col bg-white">
      <Header
        activeTab={activeTab}
        onSelectTab={handleSelectTab}
        auth={auth}
        onOpenAccount={() => setAccountModalOpen(true)}
        onOpenPrivacy={() => setPolicyModalOpen(true)}
      />

      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-6 sm:px-6 sm:py-8">
        {bootstrapError && (
          <div className="rounded-2xl bg-[var(--mw-danger-soft)] p-6 text-center text-sm font-bold text-[var(--mw-danger)]">
            {bootstrapError}
          </div>
        )}

        {!bootstrap && !bootstrapError && (
          <div className="mw-surface grid min-h-[320px] place-items-center p-10 text-sm font-semibold text-[var(--mw-muted)]">
            밀위키 장보기 데이터를 불러오는 중...
          </div>
        )}

        {bootstrap && shareCode && (
          <>
            {shareLoadError ? (
              <div className="mw-surface space-y-3 p-8 text-center">
                <p className="text-base font-extrabold text-[var(--mw-ink)]">{shareLoadError}</p>
                <button
                  type="button"
                  onClick={() => navigate("/calculator", "calculator")}
                  className="mw-btn-primary"
                >
                  밀프랩 계산기로 이동
                </button>
              </div>
            ) : sharedSnapshot ? (
              <SharedPlanView
                snapshot={sharedSnapshot}
                disclosure={bootstrap.affiliates.coupang_disclosure}
                onImportToCalculator={(snap) => {
                  setPeople(snap.people);
                  setBudgetKrw(snap.budget_krw);
                  setItems(snap.items);
                  setOwnedIds(snap.owned_ingredient_ids);
                  navigate("/calculator", "calculator");
                  showToast(`"${snap.title}" 장보기 리스트를 불러왔어요.`);
                }}
                onGoHome={() => navigate("/calculator", "calculator")}
              />
            ) : (
              <div className="mw-surface grid min-h-[260px] place-items-center p-8 text-sm text-[var(--mw-muted)]">
                공유된 장보기 리스트를 여는 중...
              </div>
            )}
          </>
        )}

        {bootstrap && !shareCode && activeTab === "calculator" && (
          <CalculatorView
            bootstrap={bootstrap}
            people={people}
            budgetKrw={budgetKrw}
            items={items}
            ownedIds={ownedIds}
            calculation={calculation}
            calculating={calculating}
            calcError={calcError}
            onChangePeople={setPeople}
            onChangeBudget={setBudgetKrw}
            onChangeItems={setItems}
            onToggleOwned={handleToggleOwned}
            onApplyPreset={handleApplyPreset}
            onApplySmartPlan={(nextItems, title, nextOwned) => {
              setItems(nextItems);
              if (nextOwned) setOwnedIds(nextOwned);
              showToast(`"${title}" 식단을 계산기에 적용했어요!`);
            }}
            onOpenShare={() => setShareModalOpen(true)}
            onSaveToLedger={(mode) => void handleSaveCalcToLedger(mode)}
            onSavePlan={() => void handleSavePlan()}
            savedToast={toast}
          />
        )}

        {bootstrap && !shareCode && activeTab === "ledger" && (
          <LedgerCalendarView
            auth={auth}
            month={month}
            onChangeMonth={setMonth}
            monthlyBudget={activeMonthlyBudget}
            onUpdateMonthlyBudget={(b) => void handleUpdateMonthlyBudget(b)}
            entries={activeEntries}
            savedPlans={activePlans}
            menus={bootstrap.menus}
            localCountForSync={localEntries.length}
            onAddEntry={handleAddLedgerEntry}
            onDeleteEntry={handleDeleteLedgerEntry}
            onImportLocalToCloud={handleImportLocalToCloud}
            onLoadSavedPlan={handleLoadSavedPlan}
            onDeleteSavedPlan={(id) => void handleDeleteSavedPlan(id)}
            onOpenAccount={() => setAccountModalOpen(true)}
          />
        )}

        {bootstrap && !shareCode && activeTab === "menus" && (
          <MenuDirectoryView
            menus={bootstrap.menus}
            ingredients={bootstrap.ingredients}
            focusedMenuId={focusedMenuId}
            onFocusMenu={(id) => {
              if (id) navigate(`/menu/${id}`, "menus", id);
              else navigate("/menus", "menus", null);
            }}
            onCalculateWithMenu={(menuId, servings) => {
              setItems([{ menu_id: menuId, servings }]);
              setOwnedIds([]);
              navigate("/calculator", "calculator");
              showToast("선택한 메뉴로 5끼 장보기 계산을 시작합니다!");
            }}
          />
        )}
      </main>

      <footer className="mt-12 border-t border-[var(--mw-line)] bg-[var(--mw-wash-2)]">
        <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-4 py-6 text-xs text-[var(--mw-muted)] sm:px-6">
          <div>
            <strong className="text-[var(--mw-ink)]">밀위키 / MealWiki</strong>{" "}
            <span>(mealwiki.wingcraft.co)</span>
            {bootstrap && (
              <p className="mt-1">{bootstrap.affiliates.coupang_disclosure}</p>
            )}
          </div>
          <div className="flex flex-wrap items-center gap-4 font-semibold">
            <button
              type="button"
              onClick={() => setPolicyModalOpen(true)}
              className="hover:text-[var(--mw-ink)] hover:underline"
            >
              개인정보처리방침 / 보안 원칙
            </button>
            <a
              href="https://tripwiki.wingcraft.co"
              target="_blank"
              rel="noopener noreferrer"
              className="hover:text-[var(--mw-ink)] hover:underline"
            >
              자매 사이트: 트립위키
            </a>
          </div>
        </div>
      </footer>

      {bootstrap && calculation && (
        <ShareModal
          open={shareModalOpen}
          onClose={() => setShareModalOpen(false)}
          people={people}
          budgetKrw={budgetKrw}
          items={items}
          ownedIngredientIds={ownedIds}
          calculation={calculation}
          kakaoJsKey={bootstrap.brand.kakao_js_key}
        />
      )}

      <AccountModal
        open={accountModalOpen}
        onClose={() => setAccountModalOpen(false)}
        auth={auth}
        onUpdateAccount={handleUpdateAccount}
        onLogout={handleLogout}
        onDeleteAccount={handleDeleteAccount}
      />

      <PolicyModal
        open={policyModalOpen}
        onClose={() => setPolicyModalOpen(false)}
        disclosure={
          bootstrap?.affiliates.coupang_disclosure ||
          "이 페이지는 쿠팡 파트너스 활동의 일환으로, 이에 따른 일정액의 수수료를 제공받습니다."
        }
      />
    </div>
  );
}
