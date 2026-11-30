use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlanItemInput {
    pub menu_id: String,
    pub servings: i32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CalculateRequest {
    pub people: i32,
    pub budget_krw: i32,
    pub items: Vec<PlanItemInput>,
    #[serde(default)]
    pub owned_ingredient_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SelectedPackageLine {
    pub package_id: String,
    pub label: String,
    pub grams: i32,
    pub unit_price: i32,
    pub count: i32,
    pub subtotal: i32,
    pub coupang_url: String,
    pub fallback_url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ShoppingIngredientLine {
    pub ingredient_id: String,
    pub name: String,
    pub category: String,
    pub unit_label: String,
    pub needed_grams: i32,
    pub bought_grams: i32,
    pub leftover_grams: i32,
    pub owned: bool,
    pub total_price: i32,
    pub packages: Vec<SelectedPackageLine>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MealkitComparisonLine {
    pub menu_id: String,
    pub menu_name: String,
    pub servings: i32,
    pub mealkit_id: String,
    pub mealkit_name: String,
    pub mealkit_pack_servings: i32,
    pub mealkit_packs_needed: i32,
    pub mealkit_total_price: i32,
    pub mealkit_per_serving: i32,
    pub mealkit_cook_time_min: i32,
    pub mealkit_url: String,
    pub mealkit_fallback_url: String,
    pub diy_estimated_total: i32,
    pub diy_per_serving: i32,
    pub diy_cook_time_min: i32,
    pub savings_vs_mealkit: i32,
    pub delivery_estimated_total: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LeftoverSuggestion {
    pub menu_id: String,
    pub menu_name: String,
    pub subtitle: String,
    pub matched_ingredients: Vec<String>,
    pub match_ratio: f32,
    pub estimated_extra_cost: i32,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CalculateResponse {
    pub people: i32,
    pub total_servings: i32,
    pub budget_krw: i32,
    pub total_diy_cost: i32,
    pub diy_cost_before_owned: i32,
    pub owned_savings: i32,
    pub diy_per_serving: i32,
    pub budget_remaining: i32,
    pub total_mealkit_cost: i32,
    pub mealkit_per_serving: i32,
    pub savings_vs_mealkit: i32,
    pub total_delivery_cost: i32,
    pub savings_vs_delivery: i32,
    pub total_cook_time_min: i32,
    pub shopping_list: Vec<ShoppingIngredientLine>,
    pub mealkit_comparisons: Vec<MealkitComparisonLine>,
    pub leftover_suggestions: Vec<LeftoverSuggestion>,
    pub price_updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AuthUserView {
    pub authenticated: bool,
    pub google_oauth_enabled: bool,
    pub nickname: Option<String>,
    pub avatar_url: Option<String>,
    pub email_masked: Option<String>,
    pub monthly_budget: Option<i32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct UpdateAccountRequest {
    pub nickname: Option<String>,
    pub monthly_budget: Option<i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerEntry {
    pub id: String,
    pub entry_date: String,
    pub meal_slot: String,
    pub title: String,
    pub menu_id: Option<String>,
    pub mode: String,
    pub servings: i32,
    pub spent_krw: i32,
    pub saved_krw: i32,
    pub note: String,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CreateLedgerEntryRequest {
    pub entry_date: String,
    pub meal_slot: String,
    pub title: String,
    pub menu_id: Option<String>,
    pub mode: String,
    pub servings: i32,
    pub spent_krw: i32,
    pub saved_krw: i32,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ImportLedgerRequest {
    pub entries: Vec<CreateLedgerEntryRequest>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LedgerSummaryResponse {
    pub month: String,
    pub monthly_budget: i32,
    pub total_spent: i32,
    pub total_saved: i32,
    pub meal_count: i32,
    pub mealprep_count: i32,
    pub mealkit_count: i32,
    pub entries: Vec<LedgerEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedPlan {
    pub id: String,
    pub title: String,
    pub budget_krw: i32,
    pub people: i32,
    pub items: Vec<PlanItemInput>,
    pub owned_ingredient_ids: Vec<String>,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CreateSavedPlanRequest {
    pub title: String,
    pub budget_krw: i32,
    pub people: i32,
    pub items: Vec<PlanItemInput>,
    #[serde(default)]
    pub owned_ingredient_ids: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CreateShareRequest {
    pub title: String,
    pub people: i32,
    pub budget_krw: i32,
    pub items: Vec<PlanItemInput>,
    #[serde(default)]
    pub owned_ingredient_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SharedPlanSnapshot {
    pub share_code: String,
    pub title: String,
    pub people: i32,
    pub budget_krw: i32,
    pub items: Vec<PlanItemInput>,
    pub owned_ingredient_ids: Vec<String>,
    pub calculation: CalculateResponse,
    pub expires_at: String,
    pub view_count: i64,
    pub created_at: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct TrackClickRequest {
    pub item_key: String,
    pub item_type: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ClickStat {
    pub item_key: String,
    pub item_type: String,
    pub click_count: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RecommendRequest {
    pub people: i32,
    pub target_servings: i32,
    pub budget_krw: i32,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub owned_ingredient_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RecommendedPlan {
    pub title: String,
    pub reason: String,
    pub items: Vec<PlanItemInput>,
    pub menu_names: Vec<String>,
    pub shared_ingredients: Vec<String>,
    pub total_servings: i32,
    pub total_diy_cost: i32,
    pub diy_per_serving: i32,
    pub budget_remaining: i32,
    pub savings_vs_mealkit: i32,
    pub savings_vs_delivery: i32,
    pub total_leftover_grams: i32,
    pub fits_budget: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RecommendResponse {
    pub recommendations: Vec<RecommendedPlan>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FridgeRequest {
    pub owned_ingredient_ids: Vec<String>,
    #[serde(default = "default_fridge_servings")]
    pub servings: i32,
}

fn default_fridge_servings() -> i32 {
    3
}

#[derive(Clone, Debug, Serialize)]
pub struct FridgeMenuMatch {
    pub menu_id: String,
    pub menu_name: String,
    pub subtitle: String,
    pub tags: Vec<String>,
    pub cook_time_min: i32,
    pub matched_ingredients: Vec<String>,
    pub missing_ingredients: Vec<String>,
    pub match_percent: i32,
    pub extra_cost_krw: i32,
    pub extra_per_serving: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct FridgeResponse {
    pub servings: i32,
    pub matches: Vec<FridgeMenuMatch>,
}
