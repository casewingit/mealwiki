export interface PackageDef {
  id: string;
  label: string;
  grams: number;
  price: number;
}

export interface IngredientDef {
  id: string;
  name: string;
  category: string;
  unit_label: string;
  packages: PackageDef[];
}

export interface MenuIngredientReq {
  ingredient_id: string;
  grams_per_serving: number;
}

export interface MealkitDef {
  id: string;
  name: string;
  servings: number;
  price: number;
  cook_time_min: number;
}

export interface MenuDef {
  id: string;
  name: string;
  subtitle: string;
  cook_time_min: number;
  storage_note: string;
  prep_tip: string;
  kcal_per_serving: number;
  protein_g_per_serving: number;
  delivery_price_per_serving: number;
  tags: string[];
  ingredients: MenuIngredientReq[];
  mealkit: MealkitDef;
}

export interface PlanItemInput {
  menu_id: string;
  servings: number;
}

export interface PresetDef {
  id: string;
  badge: string;
  title: string;
  description: string;
  people: number;
  budget_krw: number;
  items: PlanItemInput[];
}

export interface KitchenEssential {
  id: string;
  badge: string;
  title: string;
  description: string;
  price_hint: string;
  tags: string[];
  url: string;
  fallback_url?: string;
}

export interface CoupangBannerConfig {
  enabled: boolean;
  src: string;
  height: number;
}

export interface AuthUserView {
  authenticated: boolean;
  google_oauth_enabled: boolean;
  nickname: string | null;
  avatar_url: string | null;
  email_masked: string | null;
  monthly_budget: number | null;
}

export interface ClickStat {
  item_key: string;
  item_type: string;
  click_count: number;
}

export interface BootstrapResponse {
  brand: {
    name: string;
    domain: string;
    tagline: string;
    kakao_js_key: string | null;
  };
  analytics: {
    ga4_measurement_id: string | null;
    clarity_project_id: string | null;
  };
  auth: AuthUserView;
  affiliates: {
    price_updated_at: string;
    coupang_disclosure: string;
    coupang_banner: CoupangBannerConfig;
    kitchen_essentials: KitchenEssential[];
  };
  menus: MenuDef[];
  ingredients: IngredientDef[];
  presets: PresetDef[];
  popular_clicks: ClickStat[];
}

export interface SelectedPackageLine {
  package_id: string;
  label: string;
  grams: number;
  unit_price: number;
  count: number;
  subtotal: number;
  coupang_url: string;
  fallback_url: string;
}

export interface ShoppingIngredientLine {
  ingredient_id: string;
  name: string;
  category: string;
  unit_label: string;
  needed_grams: number;
  bought_grams: number;
  leftover_grams: number;
  owned: boolean;
  total_price: number;
  packages: SelectedPackageLine[];
}

export interface MealkitComparisonLine {
  menu_id: string;
  menu_name: string;
  servings: number;
  mealkit_id: string;
  mealkit_name: string;
  mealkit_pack_servings: number;
  mealkit_packs_needed: number;
  mealkit_total_price: number;
  mealkit_per_serving: number;
  mealkit_cook_time_min: number;
  mealkit_url: string;
  mealkit_fallback_url: string;
  diy_estimated_total: number;
  diy_per_serving: number;
  diy_cook_time_min: number;
  savings_vs_mealkit: number;
  delivery_estimated_total: number;
}

export interface LeftoverSuggestion {
  menu_id: string;
  menu_name: string;
  subtitle: string;
  matched_ingredients: string[];
  match_ratio: number;
  estimated_extra_cost: number;
  tags: string[];
}

export interface CalculateResponse {
  people: number;
  total_servings: number;
  budget_krw: number;
  total_diy_cost: number;
  diy_cost_before_owned: number;
  owned_savings: number;
  diy_per_serving: number;
  budget_remaining: number;
  total_mealkit_cost: number;
  mealkit_per_serving: number;
  savings_vs_mealkit: number;
  total_delivery_cost: number;
  savings_vs_delivery: number;
  total_cook_time_min: number;
  shopping_list: ShoppingIngredientLine[];
  mealkit_comparisons: MealkitComparisonLine[];
  leftover_suggestions: LeftoverSuggestion[];
  price_updated_at: string;
}

export type MealSlot = "breakfast" | "lunch" | "dinner" | "prep";
export type CookMode = "mealprep" | "mealkit" | "homecook" | "eatout";

export interface LedgerEntry {
  id: string;
  entry_date: string;
  meal_slot: MealSlot;
  title: string;
  menu_id: string | null;
  mode: CookMode;
  servings: number;
  spent_krw: number;
  saved_krw: number;
  note: string;
  created_at: string;
}

export interface CreateLedgerEntryInput {
  entry_date: string;
  meal_slot: MealSlot;
  title: string;
  menu_id: string | null;
  mode: CookMode;
  servings: number;
  spent_krw: number;
  saved_krw: number;
  note: string;
}

export interface LedgerSummaryResponse {
  month: string;
  monthly_budget: number;
  total_spent: number;
  total_saved: number;
  meal_count: number;
  mealprep_count: number;
  mealkit_count: number;
  entries: LedgerEntry[];
}

export interface SavedPlan {
  id: string;
  title: string;
  budget_krw: number;
  people: number;
  items: PlanItemInput[];
  owned_ingredient_ids: string[];
  created_at: string;
}

export interface SharedPlanSnapshot {
  share_code: string;
  title: string;
  people: number;
  budget_krw: number;
  items: PlanItemInput[];
  owned_ingredient_ids: string[];
  calculation: CalculateResponse;
  expires_at: string;
  view_count: number;
  created_at: string;
}

export interface RecommendedPlan {
  title: string;
  reason: string;
  items: PlanItemInput[];
  menu_names: string[];
  shared_ingredients: string[];
  total_servings: number;
  total_diy_cost: number;
  diy_per_serving: number;
  budget_remaining: number;
  savings_vs_mealkit: number;
  savings_vs_delivery: number;
  total_leftover_grams: number;
  fits_budget: boolean;
}

export interface FridgeMenuMatch {
  menu_id: string;
  menu_name: string;
  subtitle: string;
  tags: string[];
  cook_time_min: number;
  matched_ingredients: string[];
  missing_ingredients: string[];
  match_percent: number;
  extra_cost_krw: number;
  extra_per_serving: number;
}
