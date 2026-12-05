use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::affiliates::AffiliatesConfig;
use crate::models::{
    CalculateRequest, CalculateResponse, FridgeMenuMatch, FridgeRequest, FridgeResponse,
    LeftoverSuggestion, MealkitComparisonLine, PlanItemInput, RecommendRequest, RecommendResponse,
    RecommendedPlan, SelectedPackageLine, ShoppingIngredientLine,
};

#[derive(Clone, Debug, Serialize)]
pub struct PackageDef {
    pub id: String,
    pub label: String,
    pub grams: i32,
    pub price: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct IngredientDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub unit_label: String,
    pub packages: Vec<PackageDef>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MenuIngredientReq {
    pub ingredient_id: String,
    pub grams_per_serving: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct MealkitDef {
    pub id: String,
    pub name: String,
    pub servings: i32,
    pub price: i32,
    pub cook_time_min: i32,
}

#[derive(Clone, Debug, Serialize)]
pub struct MenuDef {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub cook_time_min: i32,
    pub storage_note: String,
    pub prep_tip: String,
    pub kcal_per_serving: i32,
    pub protein_g_per_serving: i32,
    pub delivery_price_per_serving: i32,
    pub tags: Vec<String>,
    pub ingredients: Vec<MenuIngredientReq>,
    pub mealkit: MealkitDef,
}

#[derive(Clone, Debug, Serialize)]
pub struct PresetDef {
    pub id: String,
    pub badge: String,
    pub title: String,
    pub description: String,
    pub people: i32,
    pub budget_krw: i32,
    pub items: Vec<PlanItemInput>,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub ingredients: Vec<IngredientDef>,
    pub ingredients_by_id: HashMap<String, IngredientDef>,
    pub menus: Vec<MenuDef>,
    pub menus_by_id: HashMap<String, MenuDef>,
    pub presets: Vec<PresetDef>,
}

impl Catalog {
    pub fn build() -> Self {
        let ingredients = build_ingredients();
        let ingredients_by_id = ingredients
            .iter()
            .cloned()
            .map(|i| (i.id.clone(), i))
            .collect();
        let menus = build_menus();
        let menus_by_id = menus.iter().cloned().map(|m| (m.id.clone(), m)).collect();
        let presets = build_presets();

        Self {
            ingredients,
            ingredients_by_id,
            menus,
            menus_by_id,
            presets,
        }
    }

    pub fn calculate(
        &self,
        req: &CalculateRequest,
        affiliates: &AffiliatesConfig,
    ) -> Result<CalculateResponse, String> {
        if req.people < 1 || req.people > 12 {
            return Err("인원은 1~12명 사이로 입력해 주세요.".to_string());
        }
        if req.budget_krw < 5_000 || req.budget_krw > 2_000_000 {
            return Err("예산은 5,000원~2,000,000원 사이로 입력해 주세요.".to_string());
        }
        if req.items.is_empty() || req.items.len() > 15 {
            return Err("메뉴는 1~15개 사이로 선택해 주세요.".to_string());
        }

        // Merge duplicate menu entries safely
        let mut merged_items: Vec<(String, i32)> = Vec::new();
        let mut item_index: HashMap<String, usize> = HashMap::new();
        let mut total_servings: i32 = 0;

        for item in &req.items {
            if item.servings < 1 || item.servings > 40 {
                return Err("메뉴별 끼니 수는 1~40인분 사이로 입력해 주세요.".to_string());
            }
            if !self.menus_by_id.contains_key(&item.menu_id) {
                return Err(format!("알 수 없는 메뉴입니다: {}", item.menu_id));
            }
            total_servings = total_servings.saturating_add(item.servings);
            if let Some(&idx) = item_index.get(&item.menu_id) {
                merged_items[idx].1 = merged_items[idx].1.saturating_add(item.servings);
            } else {
                item_index.insert(item.menu_id.clone(), merged_items.len());
                merged_items.push((item.menu_id.clone(), item.servings));
            }
        }

        let owned_set: HashSet<&str> = req
            .owned_ingredient_ids
            .iter()
            .map(String::as_str)
            .collect();

        // Aggregate required grams across all chosen menus
        let mut needed_by_ingredient: HashMap<String, i32> = HashMap::new();
        let mut total_cook_time_min: i32 = 0;
        let mut total_delivery_cost: i32 = 0;

        for (menu_id, servings) in &merged_items {
            let menu = &self.menus_by_id[menu_id];
            // Batch cooking time scales gently with extra servings rather than linearly
            let scaled_cook = menu.cook_time_min + ((*servings - 1).max(0) * 2).min(20);
            total_cook_time_min += scaled_cook;
            total_delivery_cost += menu.delivery_price_per_serving * *servings;

            for ing_req in &menu.ingredients {
                let entry = needed_by_ingredient
                    .entry(ing_req.ingredient_id.clone())
                    .or_insert(0);
                *entry += ing_req.grams_per_serving * *servings;
            }
        }

        // Convert required grams -> optimal Coupang purchase packages
        let mut shopping_list: Vec<ShoppingIngredientLine> = Vec::new();
        let mut diy_cost_before_owned: i32 = 0;
        let mut total_diy_cost: i32 = 0;
        let mut leftover_map: HashMap<String, i32> = HashMap::new();

        // Keep deterministic ordering by category and catalog order
        for ing in &self.ingredients {
            let Some(&needed_grams) = needed_by_ingredient.get(&ing.id) else {
                continue;
            };
            if needed_grams <= 0 {
                continue;
            }

            let opt = select_optimal_packages(&ing.packages, needed_grams);
            let packages: Vec<SelectedPackageLine> = opt
                .counts
                .into_iter()
                .filter(|(_, count)| *count > 0)
                .map(|(pkg, count)| {
                    let (coupang_url, fallback_url) = affiliates
                        .resolve_product_urls(&pkg.id, &format!("{} {}", ing.name, pkg.label));
                    SelectedPackageLine {
                        package_id: pkg.id.clone(),
                        label: pkg.label.clone(),
                        grams: pkg.grams,
                        unit_price: pkg.price,
                        count,
                        subtotal: pkg.price * count,
                        coupang_url,
                        fallback_url,
                    }
                })
                .collect();

            let owned = owned_set.contains(ing.id.as_str());
            diy_cost_before_owned += opt.total_price;
            let effective_price = if owned { 0 } else { opt.total_price };
            total_diy_cost += effective_price;

            if opt.leftover_grams > 0 && !owned {
                leftover_map.insert(ing.id.clone(), opt.leftover_grams);
            }

            shopping_list.push(ShoppingIngredientLine {
                ingredient_id: ing.id.clone(),
                name: ing.name.clone(),
                category: ing.category.clone(),
                unit_label: ing.unit_label.clone(),
                needed_grams,
                bought_grams: opt.bought_grams,
                leftover_grams: opt.leftover_grams,
                owned,
                total_price: effective_price,
                packages,
            });
        }

        // Build per-menu mealkit comparison (using proportional DIY ingredient share)
        let mut ingredient_unit_cost_per_gram: HashMap<&str, f64> = HashMap::new();
        for line in &shopping_list {
            let effective_grams = line.needed_grams.max(1) as f64;
            ingredient_unit_cost_per_gram
                .insert(&line.ingredient_id, line.total_price as f64 / effective_grams);
        }

        let mut mealkit_comparisons: Vec<MealkitComparisonLine> = Vec::new();
        let mut total_mealkit_cost: i32 = 0;

        for (menu_id, servings) in &merged_items {
            let menu = &self.menus_by_id[menu_id];
            let mk = &menu.mealkit;
            let packs_needed = (*servings + mk.servings - 1) / mk.servings;
            let mk_total = packs_needed * mk.price;
            let mk_per_serving = mk_total / (*servings).max(1);
            total_mealkit_cost += mk_total;

            let diy_est_f64: f64 = menu
                .ingredients
                .iter()
                .map(|r| {
                    let cost_per_g = ingredient_unit_cost_per_gram
                        .get(r.ingredient_id.as_str())
                        .copied()
                        .unwrap_or(0.0);
                    cost_per_g * (r.grams_per_serving * *servings) as f64
                })
                .sum();
            let diy_estimated_total = diy_est_f64.round() as i32;
            let diy_per_serving = diy_estimated_total / (*servings).max(1);
            let (mk_url, mk_fallback_url) = affiliates.resolve_product_urls(&mk.id, &mk.name);

            mealkit_comparisons.push(MealkitComparisonLine {
                menu_id: menu.id.clone(),
                menu_name: menu.name.clone(),
                servings: *servings,
                mealkit_id: mk.id.clone(),
                mealkit_name: mk.name.clone(),
                mealkit_pack_servings: mk.servings,
                mealkit_packs_needed: packs_needed,
                mealkit_total_price: mk_total,
                mealkit_per_serving: mk_per_serving,
                mealkit_cook_time_min: mk.cook_time_min,
                mealkit_url: mk_url,
                mealkit_fallback_url: mk_fallback_url,
                diy_estimated_total,
                diy_per_serving,
                diy_cook_time_min: menu.cook_time_min,
                savings_vs_mealkit: mk_total - diy_estimated_total,
                delivery_estimated_total: menu.delivery_price_per_serving * *servings,
            });
        }

        // Suggest next menus that consume leftover ingredients (excluding already selected menus)
        let selected_menu_ids: HashSet<&str> =
            merged_items.iter().map(|(id, _)| id.as_str()).collect();
        let mut leftover_suggestions: Vec<LeftoverSuggestion> = Vec::new();

        if !leftover_map.is_empty() {
            for menu in &self.menus {
                if selected_menu_ids.contains(menu.id.as_str()) {
                    continue;
                }
                let mut matched_names = Vec::new();
                let mut extra_cost = 0;

                for ing_req in &menu.ingredients {
                    // Check for 2 servings of the leftover follow-up meal
                    let need_2 = ing_req.grams_per_serving * 2;
                    let avail = leftover_map.get(&ing_req.ingredient_id).copied().unwrap_or(0);
                    if avail >= (ing_req.grams_per_serving / 2).max(20) {
                        if let Some(def) = self.ingredients_by_id.get(&ing_req.ingredient_id) {
                            matched_names.push(format!("{} {}g 남음", def.name, avail));
                        }
                        if avail < need_2 {
                            if let Some(def) = self.ingredients_by_id.get(&ing_req.ingredient_id) {
                                extra_cost +=
                                    select_optimal_packages(&def.packages, need_2 - avail)
                                        .total_price;
                            }
                        }
                    } else if !owned_set.contains(ing_req.ingredient_id.as_str()) {
                        if let Some(def) = self.ingredients_by_id.get(&ing_req.ingredient_id) {
                            extra_cost +=
                                select_optimal_packages(&def.packages, need_2).total_price;
                        }
                    }
                }

                if !matched_names.is_empty() {
                    let ratio = matched_names.len() as f32 / menu.ingredients.len().max(1) as f32;
                    leftover_suggestions.push(LeftoverSuggestion {
                        menu_id: menu.id.clone(),
                        menu_name: menu.name.clone(),
                        subtitle: menu.subtitle.clone(),
                        matched_ingredients: matched_names,
                        match_ratio: (ratio * 100.0).round() / 100.0,
                        estimated_extra_cost: extra_cost,
                        tags: menu.tags.clone(),
                    });
                }
            }

            leftover_suggestions.sort_by(|a, b| {
                b.matched_ingredients
                    .len()
                    .cmp(&a.matched_ingredients.len())
                    .then_with(|| a.estimated_extra_cost.cmp(&b.estimated_extra_cost))
            });
            leftover_suggestions.truncate(3);
        }

        let owned_savings = diy_cost_before_owned - total_diy_cost;
        let diy_per_serving = total_diy_cost / total_servings.max(1);
        let mealkit_per_serving = total_mealkit_cost / total_servings.max(1);

        Ok(CalculateResponse {
            people: req.people,
            total_servings,
            budget_krw: req.budget_krw,
            total_diy_cost,
            diy_cost_before_owned,
            owned_savings,
            diy_per_serving,
            budget_remaining: req.budget_krw - total_diy_cost,
            total_mealkit_cost,
            mealkit_per_serving,
            savings_vs_mealkit: total_mealkit_cost - total_diy_cost,
            total_delivery_cost,
            savings_vs_delivery: total_delivery_cost - total_diy_cost,
            total_cook_time_min,
            shopping_list,
            mealkit_comparisons,
            leftover_suggestions,
            price_updated_at: affiliates.price_updated_at.clone(),
        })
    }

    /// Smart Budget Auto-Planner: evaluates single and 2-menu combinations sharing ingredients
    /// to find the top 3 plans that fit the user's budget and minimize leftover waste.
    pub fn recommend(
        &self,
        req: &RecommendRequest,
        affiliates: &AffiliatesConfig,
    ) -> Result<RecommendResponse, String> {
        if !(1..=12).contains(&req.people) {
            return Err("인원은 1~12명 사이로 입력해 주세요.".to_string());
        }
        if !(2..=28).contains(&req.target_servings) {
            return Err("목표 끼니 수는 2~28끼 사이로 입력해 주세요.".to_string());
        }
        if !(10_000..=1_000_000).contains(&req.budget_krw) {
            return Err("예산은 10,000원~1,000,000원 사이로 입력해 주세요.".to_string());
        }

        let tag_filter = req
            .tag
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty() && *t != "전체");

        let pool_menus: Vec<&MenuDef> = self
            .menus
            .iter()
            .filter(|m| {
                tag_filter
                    .map(|t| m.tags.iter().any(|mt| mt == t))
                    .unwrap_or(true)
            })
            .collect();

        let candidates_src = if pool_menus.is_empty() {
            self.menus.iter().collect::<Vec<_>>()
        } else {
            pool_menus
        };

        let mut candidates: Vec<(i64, RecommendedPlan)> = Vec::new();

        // 1. Single-menu plans
        for m in &candidates_src {
            let items = vec![PlanItemInput {
                menu_id: m.id.clone(),
                servings: req.target_servings,
            }];
            let calc_req = CalculateRequest {
                people: req.people,
                budget_krw: req.budget_krw,
                items: items.clone(),
                owned_ingredient_ids: req.owned_ingredient_ids.clone(),
            };
            if let Ok(calc) = self.calculate(&calc_req, affiliates) {
                let total_leftover: i32 = calc
                    .shopping_list
                    .iter()
                    .filter(|l| !l.owned)
                    .map(|l| l.leftover_grams)
                    .sum();
                let fits = calc.budget_remaining >= 0;
                // Prefer variety (2-menu) slightly when servings >= 4
                let variety_bonus: i64 = if req.target_servings < 4 { 4000 } else { 0 };
                let score = score_plan(&calc, total_leftover, 0, variety_bonus);
                candidates.push((
                    score,
                    RecommendedPlan {
                        title: format!("{} 집중 {}끼", m.name, req.target_servings),
                        reason: format!(
                            "단일 메뉴 대량 조리로 간편하게! 1끼당 {}원",
                            calc.diy_per_serving
                        ),
                        items,
                        menu_names: vec![m.name.clone()],
                        shared_ingredients: Vec::new(),
                        total_servings: calc.total_servings,
                        total_diy_cost: calc.total_diy_cost,
                        diy_per_serving: calc.diy_per_serving,
                        budget_remaining: calc.budget_remaining,
                        savings_vs_mealkit: calc.savings_vs_mealkit,
                        savings_vs_delivery: calc.savings_vs_delivery,
                        total_leftover_grams: total_leftover,
                        fits_budget: fits,
                    },
                ));
            }
        }

        // 2. Two-menu shared-ingredient combinations (when target_servings >= 4)
        if req.target_servings >= 4 {
            let s1 = (req.target_servings + 1) / 2;
            let s2 = req.target_servings - s1;

            for i in 0..candidates_src.len() {
                for j in (i + 1)..candidates_src.len() {
                    let m1 = candidates_src[i];
                    let m2 = candidates_src[j];

                    let set1: HashSet<&str> = m1
                        .ingredients
                        .iter()
                        .map(|r| r.ingredient_id.as_str())
                        .collect();
                    let shared: Vec<String> = m2
                        .ingredients
                        .iter()
                        .filter(|r| set1.contains(r.ingredient_id.as_str()))
                        .filter_map(|r| self.ingredients_by_id.get(&r.ingredient_id))
                        .map(|def| def.name.clone())
                        .collect();

                    // Only pair menus that share at least 2 ingredients (real shopping efficiency!)
                    if shared.len() < 2 {
                        continue;
                    }

                    let items = vec![
                        PlanItemInput {
                            menu_id: m1.id.clone(),
                            servings: s1,
                        },
                        PlanItemInput {
                            menu_id: m2.id.clone(),
                            servings: s2,
                        },
                    ];
                    let calc_req = CalculateRequest {
                        people: req.people,
                        budget_krw: req.budget_krw,
                        items: items.clone(),
                        owned_ingredient_ids: req.owned_ingredient_ids.clone(),
                    };
                    if let Ok(calc) = self.calculate(&calc_req, affiliates) {
                        let total_leftover: i32 = calc
                            .shopping_list
                            .iter()
                            .filter(|l| !l.owned)
                            .map(|l| l.leftover_grams)
                            .sum();
                        let fits = calc.budget_remaining >= 0;
                        let score = score_plan(&calc, total_leftover, shared.len() as i64, 5500);
                        candidates.push((
                            score,
                            RecommendedPlan {
                                title: format!("{} + {} ({}끼)", m1.name, m2.name, req.target_servings),
                                reason: format!(
                                    "{} 등 {}개 재료를 공유해 낭비를 줄인 2종 식단",
                                    shared.iter().take(2).cloned().collect::<Vec<_>>().join(", "),
                                    shared.len()
                                ),
                                items,
                                menu_names: vec![m1.name.clone(), m2.name.clone()],
                                shared_ingredients: shared,
                                total_servings: calc.total_servings,
                                total_diy_cost: calc.total_diy_cost,
                                diy_per_serving: calc.diy_per_serving,
                                budget_remaining: calc.budget_remaining,
                                savings_vs_mealkit: calc.savings_vs_mealkit,
                                savings_vs_delivery: calc.savings_vs_delivery,
                                total_leftover_grams: total_leftover,
                                fits_budget: fits,
                            },
                        ));
                    }
                }
            }
        }

        candidates.sort_by_key(|a| std::cmp::Reverse(a.0));

        // Pick top 3 diverse plans (avoid repeating the exact same lead menu)
        let mut selected: Vec<RecommendedPlan> = Vec::new();
        let mut seen_lead: HashSet<String> = HashSet::new();
        for (_, plan) in &candidates {
            if selected.len() >= 3 {
                break;
            }
            let lead = plan
                .items
                .first()
                .map(|i| i.menu_id.clone())
                .unwrap_or_default();
            if seen_lead.insert(lead) {
                selected.push(plan.clone());
            }
        }
        if selected.len() < 3 {
            for (_, plan) in candidates {
                if selected.len() >= 3 {
                    break;
                }
                if !selected.iter().any(|p| p.title == plan.title) {
                    selected.push(plan);
                }
            }
        }

        Ok(RecommendResponse {
            recommendations: selected,
        })
    }

    /// Fridge-First Matcher: ranks menus by how well they use ingredients the user already has,
    /// computing the exact extra Coupang purchase cost for ONLY the missing ingredients.
    pub fn match_fridge(
        &self,
        req: &FridgeRequest,
        affiliates: &AffiliatesConfig,
    ) -> Result<FridgeResponse, String> {
        let servings = req.servings.clamp(1, 12);
        let owned_set: HashSet<&str> = req
            .owned_ingredient_ids
            .iter()
            .map(String::as_str)
            .collect();

        let mut matches: Vec<FridgeMenuMatch> = Vec::new();

        for menu in &self.menus {
            let mut matched = Vec::new();
            let mut missing = Vec::new();

            for r in &menu.ingredients {
                let name = self
                    .ingredients_by_id
                    .get(&r.ingredient_id)
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| r.ingredient_id.clone());
                if owned_set.contains(r.ingredient_id.as_str()) {
                    matched.push(name);
                } else {
                    missing.push(name);
                }
            }

            if !owned_set.is_empty() && matched.is_empty() {
                continue;
            }

            let calc_req = CalculateRequest {
                people: 1,
                budget_krw: 100_000,
                items: vec![PlanItemInput {
                    menu_id: menu.id.clone(),
                    servings,
                }],
                owned_ingredient_ids: req.owned_ingredient_ids.clone(),
            };
            let extra_cost = self
                .calculate(&calc_req, affiliates)
                .map(|c| c.total_diy_cost)
                .unwrap_or(0);
            let match_percent =
                ((matched.len() as f64 / menu.ingredients.len().max(1) as f64) * 100.0).round()
                    as i32;

            matches.push(FridgeMenuMatch {
                menu_id: menu.id.clone(),
                menu_name: menu.name.clone(),
                subtitle: menu.subtitle.clone(),
                tags: menu.tags.clone(),
                cook_time_min: menu.cook_time_min,
                matched_ingredients: matched,
                missing_ingredients: missing,
                match_percent,
                extra_cost_krw: extra_cost,
                extra_per_serving: extra_cost / servings.max(1),
            });
        }

        matches.sort_by(|a, b| {
            b.match_percent
                .cmp(&a.match_percent)
                .then_with(|| a.extra_cost_krw.cmp(&b.extra_cost_krw))
        });
        matches.truncate(6);

        Ok(FridgeResponse { servings, matches })
    }
}

fn score_plan(
    calc: &CalculateResponse,
    total_leftover_grams: i32,
    shared_count: i64,
    variety_bonus: i64,
) -> i64 {
    let budget_score: i64 = if calc.budget_remaining >= 0 {
        // Strongly reward fitting in budget
        100_000 - (calc.total_diy_cost as i64)
    } else {
        // Penalize exceeding budget proportionally
        -100_000 - (calc.budget_remaining.abs() as i64 * 4)
    };
    let savings_bonus = (calc.savings_vs_delivery.max(0) as i64) / 3;
    let waste_penalty = (total_leftover_grams as i64) * 2;
    let shared_bonus = shared_count * 2500;
    budget_score + savings_bonus + shared_bonus + variety_bonus - waste_penalty
}

pub struct OptimalPackageResult<'a> {
    pub counts: Vec<(&'a PackageDef, i32)>,
    pub bought_grams: i32,
    pub leftover_grams: i32,
    pub total_price: i32,
}

/// Finds the exact minimum-cost combination of packages covering `needed_grams`.
/// Tie-breaks by smallest leftover grams, then fewest total packages.
pub fn select_optimal_packages<'a>(
    packages: &'a [PackageDef],
    needed_grams: i32,
) -> OptimalPackageResult<'a> {
    assert!(!packages.is_empty(), "Ingredient must have at least one package");
    let needed = needed_grams.max(1);

    // Since each ingredient has 1..3 package variants, bounded DFS / enumeration is exact and instant.
    let mut best_price = i32::MAX;
    let mut best_leftover = i32::MAX;
    let mut best_pack_count = i32::MAX;
    let mut best_counts = vec![0i32; packages.len()];
    let mut current = vec![0i32; packages.len()];

    fn dfs(
        idx: usize,
        packages: &[PackageDef],
        needed: i32,
        totals: (i32, i32, i32),
        current: &mut [i32],
        best: (&mut i32, &mut i32, &mut i32, &mut [i32]),
    ) {
        let (cur_grams,cur_price,cur_packs)=totals;
        let (best_price,best_leftover,best_pack_count,best_counts)=best;
        if cur_price > *best_price {
            return;
        }
        if cur_grams >= needed {
            let leftover = cur_grams - needed;
            let better = cur_price < *best_price
                || (cur_price == *best_price && leftover < *best_leftover)
                || (cur_price == *best_price
                    && leftover == *best_leftover
                    && cur_packs < *best_pack_count);
            if better {
                *best_price = cur_price;
                *best_leftover = leftover;
                *best_pack_count = cur_packs;
                best_counts.copy_from_slice(current);
            }
            return;
        }
        if idx == packages.len() {
            return;
        }

        let pkg = &packages[idx];
        let remaining = needed - cur_grams;
        let max_count = (remaining + pkg.grams - 1) / pkg.grams;

        // If this is the last package type, we must pick at least `max_count`
        let start = if idx + 1 == packages.len() {
            max_count
        } else {
            0
        };

        for c in start..=max_count {
            current[idx] = c;
            dfs(
                idx + 1,
                packages,
                needed,
                (cur_grams + c * pkg.grams,
                cur_price + c * pkg.price,
                cur_packs + c),
                current,
                (best_price,
                best_leftover,
                best_pack_count,
                best_counts),
            );
        }
        current[idx] = 0;
    }

    dfs(
        0,
        packages,
        needed,
        (0,0,0),
        &mut current,
        (&mut best_price,
        &mut best_leftover,
        &mut best_pack_count,
        &mut best_counts),
    );

    let bought_grams = needed + best_leftover;
    let counts = packages
        .iter()
        .zip(best_counts)
        .collect::<Vec<_>>();

    OptimalPackageResult {
        counts,
        bought_grams,
        leftover_grams: best_leftover,
        total_price: best_price,
    }
}

fn pkg(id: &str, label: &str, grams: i32, price: i32) -> PackageDef {
    PackageDef {
        id: id.to_string(),
        label: label.to_string(),
        grams,
        price,
    }
}

fn ing(
    id: &str,
    name: &str,
    category: &str,
    unit_label: &str,
    packages: Vec<PackageDef>,
) -> IngredientDef {
    IngredientDef {
        id: id.to_string(),
        name: name.to_string(),
        category: category.to_string(),
        unit_label: unit_label.to_string(),
        packages,
    }
}

fn req(ingredient_id: &str, grams_per_serving: i32) -> MenuIngredientReq {
    MenuIngredientReq {
        ingredient_id: ingredient_id.to_string(),
        grams_per_serving,
    }
}

fn build_ingredients() -> Vec<IngredientDef> {
    vec![
        // 단백질
        ing(
            "chicken-breast",
            "닭가슴살",
            "단백질",
            "g",
            vec![
                pkg("pkg-chicken-breast-500", "500g 팩", 500, 5_900),
                pkg("pkg-chicken-breast-1000", "1kg 대용량 팩", 1000, 9_900),
            ],
        ),
        ing(
            "pork-belly",
            "대패삼겹살",
            "단백질",
            "g",
            vec![
                pkg("pkg-pork-belly-500", "500g 팩", 500, 7_900),
                pkg("pkg-pork-belly-1000", "1kg 팩", 1000, 13_900),
            ],
        ),
        ing(
            "pork-shoulder",
            "돼지 앞다리살",
            "단백질",
            "g",
            vec![
                pkg("pkg-pork-shoulder-500", "500g 팩", 500, 6_500),
                pkg("pkg-pork-shoulder-1000", "1kg 팩", 1000, 11_500),
            ],
        ),
        ing(
            "beef-soup",
            "국거리 소고기",
            "단백질",
            "g",
            vec![
                pkg("pkg-beef-soup-300", "300g 팩", 300, 8_900),
                pkg("pkg-beef-soup-600", "600g 팩", 600, 16_500),
            ],
        ),
        ing(
            "tuna-can",
            "살코기 참치캔",
            "단백질",
            "g",
            vec![
                pkg("pkg-tuna-can-4", "100g × 4캔 묶음", 400, 7_200),
                pkg("pkg-tuna-can-8", "100g × 8캔 묶음", 800, 13_200),
            ],
        ),
        ing(
            "salmon",
            "생연어 필렛",
            "단백질",
            "g",
            vec![
                pkg("pkg-salmon-300", "300g 팩", 300, 12_900),
                pkg("pkg-salmon-600", "600g 팩", 600, 23_900),
            ],
        ),
        ing(
            "eggs",
            "계란 (특란 기준 1알≈60g)",
            "단백질",
            "g",
            vec![
                pkg("pkg-eggs-15", "15구 1판 (900g)", 900, 4_900),
                pkg("pkg-eggs-30", "30구 대용량 (1,800g)", 1800, 8_500),
            ],
        ),
        ing(
            "tofu",
            "부침용 두부",
            "단백질",
            "g",
            vec![
                pkg("pkg-tofu-300", "300g 1모", 300, 1_800),
                pkg("pkg-tofu-600", "300g × 2모 묶음", 600, 3_200),
            ],
        ),
        ing(
            "soft-tofu",
            "순두부",
            "단백질",
            "g",
            vec![
                pkg("pkg-soft-tofu-350", "350g 1봉", 350, 1_600),
                pkg("pkg-soft-tofu-700", "350g × 2봉", 700, 2_900),
            ],
        ),
        // 주식, 면
        ing(
            "rice",
            "백미 (쌀)",
            "주식, 면",
            "g",
            vec![
                pkg("pkg-rice-2000", "2kg 1포", 2000, 7_900),
                pkg("pkg-rice-4000", "4kg 1포", 4000, 13_900),
            ],
        ),
        ing(
            "pasta",
            "스파게티 파스타면",
            "주식, 면",
            "g",
            vec![
                pkg("pkg-pasta-500", "500g 1봉", 500, 2_900),
                pkg("pkg-pasta-1000", "1kg 1봉", 1000, 4_900),
            ],
        ),
        // 채소
        ing(
            "onion",
            "양파",
            "채소",
            "g",
            vec![
                pkg("pkg-onion-1000", "1kg 망", 1000, 2_800),
                pkg("pkg-onion-2000", "2kg 망", 2000, 4_800),
            ],
        ),
        ing(
            "green-onion",
            "대파",
            "채소",
            "g",
            vec![
                pkg("pkg-green-onion-300", "손질 대파 300g", 300, 2_500),
                pkg("pkg-green-onion-500", "국산 대파 500g", 500, 3_400),
            ],
        ),
        ing(
            "broccoli-frozen",
            "냉동 브로콜리",
            "채소",
            "g",
            vec![
                pkg("pkg-broccoli-500", "500g 1봉", 500, 3_500),
                pkg("pkg-broccoli-1000", "1kg 대용량", 1000, 6_200),
            ],
        ),
        ing(
            "kimchi",
            "맛김치 (찌개용)",
            "채소",
            "g",
            vec![
                pkg("pkg-kimchi-1000", "1kg 팩", 1000, 7_900),
                pkg("pkg-kimchi-2000", "2kg 팩", 2000, 13_900),
            ],
        ),
        ing(
            "potato",
            "감자",
            "채소",
            "g",
            vec![
                pkg("pkg-potato-1000", "1kg 망", 1000, 3_900),
                pkg("pkg-potato-2000", "2kg 망", 2000, 6_900),
            ],
        ),
        ing(
            "carrot",
            "당근",
            "채소",
            "g",
            vec![
                pkg("pkg-carrot-500", "500g 팩", 500, 2_400),
                pkg("pkg-carrot-1000", "1kg 팩", 1000, 3_900),
            ],
        ),
        ing(
            "radish",
            "국산 무",
            "채소",
            "g",
            vec![pkg("pkg-radish-900", "1통 (약 900g)", 900, 2_700)],
        ),
        ing(
            "cabbage",
            "양배추",
            "채소",
            "g",
            vec![
                pkg("pkg-cabbage-800", "반통 (약 800g)", 800, 2_900),
                pkg("pkg-cabbage-1600", "1통 (약 1.6kg)", 1600, 4_600),
            ],
        ),
        ing(
            "bean-sprouts",
            "콩나물",
            "채소",
            "g",
            vec![
                pkg("pkg-bean-sprouts-300", "300g 1봉", 300, 1_500),
                pkg("pkg-bean-sprouts-600", "300g × 2봉", 600, 2_700),
            ],
        ),
        ing(
            "avocado",
            "냉동 아보카도 다이스",
            "채소",
            "g",
            vec![pkg("pkg-avocado-400", "400g 1봉", 400, 6_900)],
        ),
        ing(
            "salad-mix",
            "샐러드 채소 믹스",
            "채소",
            "g",
            vec![pkg("pkg-salad-mix-250", "250g 1팩", 250, 3_900)],
        ),
        // 양념, 소스
        ing(
            "tomato-sauce",
            "토마토 파스타 소스",
            "양념, 소스",
            "g",
            vec![pkg("pkg-tomato-sauce-600", "600g 1병", 600, 4_500)],
        ),
        ing(
            "curry-block",
            "고형 카레 / 카레가루",
            "양념, 소스",
            "g",
            vec![
                pkg("pkg-curry-block-100", "100g 1팩 (4~5인분)", 100, 2_600),
                pkg("pkg-curry-block-200", "200g 1팩 (8~10인분)", 200, 4_400),
            ],
        ),
        ing(
            "jjajang-powder",
            "볶음 춘장 / 짜장가루",
            "양념, 소스",
            "g",
            vec![
                pkg("pkg-jjajang-100", "100g 1팩 (4인분)", 100, 2_400),
                pkg("pkg-jjajang-200", "200g 1팩 (8인분)", 200, 4_100),
            ],
        ),
        ing(
            "soy-sauce",
            "진간장 (기본 양념)",
            "양념, 소스",
            "ml",
            vec![pkg("pkg-sauce-basics-500", "500ml 1병", 500, 3_400)],
        ),
        ing(
            "mayo",
            "마요네즈",
            "양념, 소스",
            "g",
            vec![pkg("pkg-mayo-300", "300g 1통", 300, 2_900)],
        ),
        ing(
            "gochujang",
            "고추장 (제육 양념)",
            "양념, 소스",
            "g",
            vec![pkg("pkg-gochujang-500", "500g 1통", 500, 4_200)],
        ),
        ing(
            "doenjang",
            "재래식 된장",
            "양념, 소스",
            "g",
            vec![pkg("pkg-doenjang-500", "500g 1통", 500, 4_300)],
        ),
    ]
}

fn build_menus() -> Vec<MenuDef> {
    vec![
        MenuDef {
            id: "chicken-rice-bowl".into(),
            name: "닭가슴살 간장 덮밥".into(),
            subtitle: "고단백 밀프랩 입문 1위 / 5끼 한 번에 소분".into(),
            cook_time_min: 30,
            storage_note: "냉장 3일 / 냉동 2주 (전자레인지 2분 30초)".into(),
            prep_tip: "닭가슴살은 한입 크기로 썰어 간장, 올리고당 살짝 졸이면 퍽퍽하지 않습니다.".into(),
            kcal_per_serving: 510,
            protein_g_per_serving: 39,
            delivery_price_per_serving: 11_500,
            tags: vec!["밀프랩".into(), "다이어트".into(), "도시락".into()],
            ingredients: vec![
                req("chicken-breast", 150),
                req("rice", 100),
                req("broccoli-frozen", 80),
                req("onion", 60),
                req("soy-sauce", 20),
            ],
            mealkit: MealkitDef {
                id: "mk-chicken-rice-bowl".into(),
                name: "닭가슴살 데리야끼 덮밥 밀키트 (2인분)".into(),
                servings: 2,
                price: 13_800,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "pork-kimchi-stew".into(),
            name: "돼지고기 김치찌개".into(),
            subtitle: "자취, 집밥 스테디셀러 / 끓일수록 깊은 맛".into(),
            cook_time_min: 25,
            storage_note: "냉장 4일 / 1인분씩 지퍼백 냉동 시 3주".into(),
            prep_tip: "앞다리살을 먼저 볶아 돼지기름을 낸 뒤 김치를 볶아야 식당 맛이 납니다.".into(),
            kcal_per_serving: 560,
            protein_g_per_serving: 28,
            delivery_price_per_serving: 12_000,
            tags: vec!["자취필수".into(), "집밥".into(), "4인가족".into()],
            ingredients: vec![
                req("pork-shoulder", 120),
                req("kimchi", 150),
                req("tofu", 80),
                req("onion", 50),
                req("green-onion", 30),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-pork-kimchi-stew".into(),
                name: "진한 돼지고기 김치찌개 밀키트 (2인분)".into(),
                servings: 2,
                price: 12_900,
                cook_time_min: 12,
            },
        },
        MenuDef {
            id: "tuna-mayo-bowl".into(),
            name: "참치마요 계란 덮밥".into(),
            subtitle: "10분 컷 자취 최강 가성비 / 재료 낭비 최소".into(),
            cook_time_min: 12,
            storage_note: "양파간장 소스만 미리 만들어두면 5분 완성".into(),
            prep_tip: "참치 기름을 꼭 짜고 양파를 간장에 살짝 졸여 올리면 느끼함이 사라집니다.".into(),
            kcal_per_serving: 590,
            protein_g_per_serving: 27,
            delivery_price_per_serving: 9_800,
            tags: vec!["초간단".into(), "자취필수".into(), "가성비".into()],
            ingredients: vec![
                req("tuna-can", 80),
                req("eggs", 120),
                req("onion", 60),
                req("rice", 100),
                req("mayo", 25),
                req("soy-sauce", 15),
            ],
            mealkit: MealkitDef {
                id: "mk-tuna-mayo-bowl".into(),
                name: "참치마요 덮밥 간편식 세트 (2인분)".into(),
                servings: 2,
                price: 9_600,
                cook_time_min: 5,
            },
        },
        MenuDef {
            id: "spicy-pork-stirfry".into(),
            name: "대패삼겹 제육볶음".into(),
            subtitle: "밥도둑 1순위 / 1kg 사서 반은 냉동 소분 추천".into(),
            cook_time_min: 20,
            storage_note: "냉장 3일 / 양념 재운 생고기는 냉동 3주".into(),
            prep_tip: "양배추와 양파를 넉넉히 넣으면 1인분 단가가 확 내려가고 포만감이 커집니다.".into(),
            kcal_per_serving: 640,
            protein_g_per_serving: 29,
            delivery_price_per_serving: 12_500,
            tags: vec!["집밥".into(), "도시락".into(), "4인가족".into()],
            ingredients: vec![
                req("pork-belly", 140),
                req("onion", 70),
                req("cabbage", 80),
                req("green-onion", 30),
                req("gochujang", 25),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-spicy-pork-stirfry".into(),
                name: "직화 불향 제육볶음 밀키트 (2인분)".into(),
                servings: 2,
                price: 13_900,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "beef-radish-soup".into(),
            name: "소고기 뭇국".into(),
            subtitle: "4인 가족, 아침 국물용 / 얼려두면 든든한 국".into(),
            cook_time_min: 35,
            storage_note: "냉장 4일 / 1인분 국물 큐브 냉동 시 4주".into(),
            prep_tip: "무와 소고기를 참기름에 먼저 볶은 뒤 물을 부으면 감칠맛이 2배 살아납니다.".into(),
            kcal_per_serving: 460,
            protein_g_per_serving: 24,
            delivery_price_per_serving: 11_000,
            tags: vec!["집밥".into(), "4인가족".into(), "대량조리".into()],
            ingredients: vec![
                req("beef-soup", 80),
                req("radish", 150),
                req("green-onion", 30),
                req("soy-sauce", 15),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-beef-radish-soup".into(),
                name: "진한 한우 소고기 뭇국 밀키트 (2인분)".into(),
                servings: 2,
                price: 12_800,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "tofu-egg-scramble".into(),
            name: "두부 계란 볶음밥".into(),
            subtitle: "한 끼 2천원대 초저예산 다이어트 식단".into(),
            cook_time_min: 15,
            storage_note: "냉장 3일 / 도시락 용기 소분 추천".into(),
            prep_tip: "두부를 으깨 수분을 날리듯 볶아주면 밥 양을 절반으로 줄여도 든든합니다.".into(),
            kcal_per_serving: 430,
            protein_g_per_serving: 25,
            delivery_price_per_serving: 10_500,
            tags: vec!["다이어트".into(), "가성비".into(), "자취필수".into()],
            ingredients: vec![
                req("tofu", 150),
                req("eggs", 120),
                req("green-onion", 30),
                req("carrot", 40),
                req("rice", 70),
                req("soy-sauce", 15),
            ],
            mealkit: MealkitDef {
                id: "mk-tofu-egg-scramble".into(),
                name: "저탄수 두부 볶음밥 간편 도시락 (2팩)".into(),
                servings: 2,
                price: 9_800,
                cook_time_min: 4,
            },
        },
        MenuDef {
            id: "curry-rice".into(),
            name: "감자 당근 카레라이스".into(),
            subtitle: "한 냄비 끓이면 5끼 해결 / 대량 밀프랩 최강자".into(),
            cook_time_min: 30,
            storage_note: "냉장 4일 / 감자는 으깨지지 않게 냉장 소분 권장".into(),
            prep_tip: "양파를 갈색빛 돌 때까지 볶아주면 고형 카레만으로도 깊은 풍미가 납니다.".into(),
            kcal_per_serving: 610,
            protein_g_per_serving: 24,
            delivery_price_per_serving: 11_000,
            tags: vec!["밀프랩".into(), "4인가족".into(), "대량조리".into()],
            ingredients: vec![
                req("pork-shoulder", 100),
                req("potato", 100),
                req("carrot", 60),
                req("onion", 80),
                req("curry-block", 25),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-curry-rice".into(),
                name: "숙성 일식 포크 카레 밀키트 (2인분)".into(),
                servings: 2,
                price: 11_900,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "soy-egg-rice".into(),
            name: "마약 계란장 덮밥".into(),
            subtitle: "한 번 담그면 5일 아침, 저녁 1분 컷".into(),
            cook_time_min: 20,
            storage_note: "반숙 기준 냉장 5일 보관".into(),
            prep_tip: "끓는 물에 계란을 6분 30초 삶아 찬물에 바로 식히면 완벽한 반숙이 됩니다.".into(),
            kcal_per_serving: 450,
            protein_g_per_serving: 20,
            delivery_price_per_serving: 8_900,
            tags: vec!["초간단".into(), "자취필수".into(), "가성비".into()],
            ingredients: vec![
                req("eggs", 180),
                req("onion", 50),
                req("green-onion", 30),
                req("soy-sauce", 30),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-soy-egg-rice".into(),
                name: "촉촉 반숙 마약 계란장 6구 세트 (2인분)".into(),
                servings: 2,
                price: 8_900,
                cook_time_min: 2,
            },
        },
        MenuDef {
            id: "chicken-curry-breast".into(),
            name: "닭가슴살 토마토 카레".into(),
            subtitle: "물리지 않는 다이어트 밀프랩 / 단백질 40g".into(),
            cook_time_min: 30,
            storage_note: "냉장 4일 / 냉동 3주 (도시락 해동 시 촉촉)".into(),
            prep_tip: "토마토 소스와 카레를 3:1로 섞으면 버터 없이도 인도풍 치킨 커리가 완성됩니다.".into(),
            kcal_per_serving: 530,
            protein_g_per_serving: 40,
            delivery_price_per_serving: 13_000,
            tags: vec!["다이어트".into(), "밀프랩".into(), "도시락".into()],
            ingredients: vec![
                req("chicken-breast", 150),
                req("tomato-sauce", 100),
                req("curry-block", 20),
                req("onion", 70),
                req("broccoli-frozen", 60),
                req("rice", 90),
            ],
            mealkit: MealkitDef {
                id: "mk-chicken-curry-breast".into(),
                name: "버터 치킨 토마토 커리 밀키트 (2인분)".into(),
                servings: 2,
                price: 14_500,
                cook_time_min: 12,
            },
        },
        MenuDef {
            id: "jjajang-rice".into(),
            name: "돼지고기 듬뿍 짜장밥".into(),
            subtitle: "짜장면 배달비 아끼는 대량 조리 효자 메뉴".into(),
            cook_time_min: 25,
            storage_note: "냉장 4일 / 1인분 소분 냉동 3주".into(),
            prep_tip: "양배추와 양파를 깍둑 썰어 듬뿍 넣으면 단맛이 살아나 설탕을 줄일 수 있습니다.".into(),
            kcal_per_serving: 630,
            protein_g_per_serving: 25,
            delivery_price_per_serving: 10_500,
            tags: vec!["대량조리".into(), "4인가족".into(), "가성비".into()],
            ingredients: vec![
                req("pork-shoulder", 100),
                req("onion", 90),
                req("cabbage", 80),
                req("potato", 70),
                req("jjajang-powder", 25),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-jjajang-rice".into(),
                name: "중화풍 유니 간짜장 밀키트 (2인분)".into(),
                servings: 2,
                price: 11_500,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "salmon-avocado-bowl".into(),
            name: "연어 아보카도 포케 볼".into(),
            subtitle: "외식 15,000원 포케를 절반 가격에 집에서".into(),
            cook_time_min: 15,
            storage_note: "생연어는 냉장 2일 이내 섭취 권장".into(),
            prep_tip: "냉동 아보카도 다이스를 쓰면 후숙 실패 없이 1인분씩 꺼내 쓰기 편합니다.".into(),
            kcal_per_serving: 540,
            protein_g_per_serving: 31,
            delivery_price_per_serving: 15_500,
            tags: vec!["다이어트".into(), "도시락".into(), "초간단".into()],
            ingredients: vec![
                req("salmon", 120),
                req("avocado", 70),
                req("salad-mix", 60),
                req("onion", 30),
                req("rice", 90),
                req("soy-sauce", 15),
            ],
            mealkit: MealkitDef {
                id: "mk-salmon-avocado-bowl".into(),
                name: "하와이안 생연어 포케 밀키트 (2인분)".into(),
                servings: 2,
                price: 21_900,
                cook_time_min: 5,
            },
        },
        MenuDef {
            id: "bean-sprout-bulgogi".into(),
            name: "콩나물 대패 불고기".into(),
            subtitle: "재료비 대비 압도적 푸짐함 / 15분 한 팬 요리".into(),
            cook_time_min: 18,
            storage_note: "냉장 2일 (콩나물 숨이 죽기 전 섭취 권장)".into(),
            prep_tip: "냄비 바닥에 콩나물을 먼저 깔고 대패삼겹과 양념을 올려 뚜껑 닫고 8분 익히면 끝!".into(),
            kcal_per_serving: 580,
            protein_g_per_serving: 27,
            delivery_price_per_serving: 13_000,
            tags: vec!["집밥".into(), "4인가족".into(), "가성비".into()],
            ingredients: vec![
                req("pork-belly", 130),
                req("bean-sprouts", 120),
                req("onion", 60),
                req("green-onion", 30),
                req("gochujang", 25),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-bean-sprout-bulgogi".into(),
                name: "매콤 콩나물 불고기 밀키트 (2인분)".into(),
                servings: 2,
                price: 13_500,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "soft-tofu-stew".into(),
            name: "얼큰 돼지고기 순두부찌개".into(),
            subtitle: "부드럽고 든든한 자취 최애 뚝배기".into(),
            cook_time_min: 20,
            storage_note: "냉장 3일 / 순두부는 냉동 시 식감이 바뀌어 냉장 권장".into(),
            prep_tip: "대파와 앞다리살을 고추장/고춧가루와 먼저 볶아 고추기름을 내는 게 핵심입니다.".into(),
            kcal_per_serving: 510,
            protein_g_per_serving: 26,
            delivery_price_per_serving: 11_500,
            tags: vec!["자취필수".into(), "집밥".into()],
            ingredients: vec![
                req("soft-tofu", 175),
                req("pork-shoulder", 80),
                req("eggs", 60),
                req("onion", 50),
                req("green-onion", 30),
                req("gochujang", 15),
                req("rice", 100),
            ],
            mealkit: MealkitDef {
                id: "mk-soft-tofu-stew".into(),
                name: "얼큰 차돌 순두부찌개 밀키트 (2인분)".into(),
                servings: 2,
                price: 12_500,
                cook_time_min: 10,
            },
        },
        MenuDef {
            id: "pasta-aglio-chicken".into(),
            name: "닭가슴살 토마토 파스타".into(),
            subtitle: "한식 질릴 때 딱 좋은 원팬 밀프랩 도시락".into(),
            cook_time_min: 22,
            storage_note: "냉장 3일 / 면을 1분 덜 삶아 소스와 버무리면 불지 않음".into(),
            prep_tip: "시판 토마토 소스에 닭가슴살과 브로콜리를 더하면 균형 잡힌 한 끼가 됩니다.".into(),
            kcal_per_serving: 580,
            protein_g_per_serving: 36,
            delivery_price_per_serving: 14_000,
            tags: vec!["밀프랩".into(), "도시락".into(), "자취필수".into()],
            ingredients: vec![
                req("pasta", 100),
                req("chicken-breast", 130),
                req("tomato-sauce", 140),
                req("broccoli-frozen", 70),
                req("onion", 50),
            ],
            mealkit: MealkitDef {
                id: "mk-pasta-aglio-chicken".into(),
                name: "뽀모도로 치킨 토마토 파스타 밀키트 (2인분)".into(),
                servings: 2,
                price: 13_900,
                cook_time_min: 12,
            },
        },
        MenuDef {
            id: "miso-pork-cabbage".into(),
            name: "양배추 대패삼겹 된장볶음".into(),
            subtitle: "속 편하고 포만감 최고 / 저탄수 밀프랩".into(),
            cook_time_min: 18,
            storage_note: "냉장 3일 / 도시락 반찬으로 훌륭".into(),
            prep_tip: "양배추를 큼직하게 썰어 강불에 3분만 볶아야 아삭한 식감이 유지됩니다.".into(),
            kcal_per_serving: 520,
            protein_g_per_serving: 24,
            delivery_price_per_serving: 12_000,
            tags: vec!["다이어트".into(), "가성비".into(), "밀프랩".into()],
            ingredients: vec![
                req("pork-belly", 120),
                req("cabbage", 160),
                req("onion", 60),
                req("doenjang", 20),
                req("rice", 90),
            ],
            mealkit: MealkitDef {
                id: "mk-miso-pork-cabbage".into(),
                name: "고소 된장 대패삼겹 양배추 볶음 밀키트 (2인분)".into(),
                servings: 2,
                price: 13_200,
                cook_time_min: 10,
            },
        },
    ]
}

fn build_presets() -> Vec<PresetDef> {
    vec![
        PresetDef {
            id: "solo-20k".into(),
            badge: "자취 1인 인기".into(),
            title: "1인 가구 일주일 3만원 컷 식단".into(),
            description: "계란, 양파, 쌀을 공유하는 2가지 메뉴 조합으로 재료 낭비 최소화 (6끼)".into(),
            people: 1,
            budget_krw: 30_000,
            items: vec![
                PlanItemInput {
                    menu_id: "tofu-egg-scramble".into(),
                    servings: 3,
                },
                PlanItemInput {
                    menu_id: "soy-egg-rice".into(),
                    servings: 3,
                },
            ],
        },
        PresetDef {
            id: "diet-protein-5".into(),
            badge: "다이어트, 도시락".into(),
            title: "직장인 고단백 5일 점심 밀프랩".into(),
            description: "닭가슴살 1kg 1팩 + 냉동 브로콜리 500g 딱 떨어지는 5끼 조합".into(),
            people: 1,
            budget_krw: 32_000,
            items: vec![
                PlanItemInput {
                    menu_id: "chicken-rice-bowl".into(),
                    servings: 3,
                },
                PlanItemInput {
                    menu_id: "pasta-aglio-chicken".into(),
                    servings: 2,
                },
            ],
        },
        PresetDef {
            id: "family-50k".into(),
            badge: "주부, 4인 가족".into(),
            title: "4인 가족 주말 장보기 5만원 플랜".into(),
            description: "앞다리살, 양파, 감자 공유! 김치찌개 4인분 + 카레라이스 4인분 (총 8인분)".into(),
            people: 4,
            budget_krw: 50_000,
            items: vec![
                PlanItemInput {
                    menu_id: "pork-kimchi-stew".into(),
                    servings: 4,
                },
                PlanItemInput {
                    menu_id: "curry-rice".into(),
                    servings: 4,
                },
            ],
        },
        PresetDef {
            id: "pork-combo-6".into(),
            badge: "밥도둑 조합".into(),
            title: "대패삼겹 1kg 완벽 소진 6끼".into(),
            description: "제육볶음 3끼 + 양배추 된장볶음 3끼로 양배추, 대패삼겹 낭비 0g 도전".into(),
            people: 2,
            budget_krw: 35_000,
            items: vec![
                PlanItemInput {
                    menu_id: "spicy-pork-stirfry".into(),
                    servings: 3,
                },
                PlanItemInput {
                    menu_id: "miso-pork-cabbage".into(),
                    servings: 3,
                },
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimal_packages_picks_cheaper_1kg_pack_for_750g() {
        let pkgs = vec![
            pkg("500", "500g", 500, 5_900),
            pkg("1000", "1kg", 1000, 9_900),
        ];
        let res = select_optimal_packages(&pkgs, 750);
        // 2x500g = 11,800 vs 1x1kg = 9,900 -> should choose 1x1kg
        assert_eq!(res.total_price, 9_900);
        assert_eq!(res.bought_grams, 1000);
        assert_eq!(res.leftover_grams, 250);
    }

    #[test]
    fn optimal_packages_picks_mixed_combination_for_1400g() {
        let pkgs = vec![
            pkg("500", "500g", 500, 5_900),
            pkg("1000", "1kg", 1000, 9_900),
        ];
        let res = select_optimal_packages(&pkgs, 1400);
        // 1x1kg + 1x500g = 15,800 vs 2x1kg = 19,800 -> should choose 1x1kg + 1x500g
        assert_eq!(res.total_price, 15_800);
        assert_eq!(res.bought_grams, 1500);
        assert_eq!(res.leftover_grams, 100);
    }

    #[test]
    fn calculate_multi_menu_aggregates_and_deducts_owned() {
        let catalog = Catalog::build();
        let affiliates = AffiliatesConfig::default();

        let req_all = CalculateRequest {
            people: 1,
            budget_krw: 35_000,
            items: vec![PlanItemInput {
                menu_id: "chicken-rice-bowl".into(),
                servings: 5,
            }],
            owned_ingredient_ids: vec![],
        };
        let r1 = catalog.calculate(&req_all, &affiliates).unwrap();
        assert_eq!(r1.total_servings, 5);
        assert!(r1.total_diy_cost > 0);
        assert!(r1.savings_vs_delivery > 0);

        let req_owned = CalculateRequest {
            owned_ingredient_ids: vec!["rice".into(), "soy-sauce".into()],
            ..req_all
        };
        let r2 = catalog.calculate(&req_owned, &affiliates).unwrap();
        assert!(r2.total_diy_cost < r1.total_diy_cost);
        assert!(r2.owned_savings > 0);
    }
}
