use std::sync::Mutex;
use std::collections::{HashMap, HashSet};
use serde::{Serialize, Deserialize};
use rand::seq::SliceRandom;

// Game structures
#[derive(Serialize, Deserialize, Clone, Debug)]
struct Clue {
    guess: String,
    a: u8,
    b: u8,
}

struct GameState {
    secret: String,
    digits: usize,
    pool: String,
    history: Vec<Clue>,
}

struct AppState(Mutex<Option<GameState>>);

// Deduction structures
#[derive(Serialize)]
struct Deduction {
    digit_states: HashMap<String, String>,
    digit_probabilities: HashMap<String, u8>,
    position_locks: Vec<Option<String>>,
    remaining_count: usize,
}

// Analysis structures
#[derive(Serialize)]
struct AnalysisResult {
    status: String,
    reason: String,
    warnings: Vec<String>,
    remaining_count: usize,
}

// Helper: Scoring logic
fn calculate_ab(secret: &str, guess: &str) -> (u8, u8) {
    if secret.len() != guess.len() {
        return (0, 0);
    }
    let secret_chars: Vec<char> = secret.chars().collect();
    let guess_chars: Vec<char> = guess.chars().collect();
    
    let mut a = 0;
    for (i, &g) in guess_chars.iter().enumerate() {
        if g == secret_chars[i] {
            a += 1;
        }
    }
    
    // Find intersection count
    let secret_set: HashSet<char> = secret_chars.iter().cloned().collect();
    let guess_set: HashSet<char> = guess_chars.iter().cloned().collect();
    let common = secret_set.intersection(&guess_set).count() as u8;
    
    let b = common - a;
    (a, b)
}

// Helper: Permutations generator
fn generate_all_candidates(digits: usize, pool: &str) -> Vec<String> {
    let chars: Vec<char> = pool.chars().collect();
    let mut result = Vec::new();
    let mut current = String::new();
    let mut used = vec![false; chars.len()];
    permute(&chars, digits, &mut current, &mut used, &mut result);
    result
}

fn permute(chars: &[char], digits: usize, current: &mut String, used: &mut [bool], result: &mut Vec<String>) {
    if current.len() == digits {
        result.push(current.clone());
        return;
    }
    for i in 0..chars.len() {
        if !used[i] {
            used[i] = true;
            current.push(chars[i]);
            permute(chars, digits, current, used, result);
            current.pop();
            used[i] = false;
        }
    }
}

// Helper: History-based filtering
fn get_remaining_candidates(history: &[Clue], digits: usize, pool: &str) -> Vec<String> {
    let mut candidates = generate_all_candidates(digits, pool);
    for clue in history {
        candidates.retain(|c| calculate_ab(c, &clue.guess) == (clue.a, clue.b));
    }
    candidates
}

// Helper: Statuses and Probabilities deduction
fn deduce_digit_statuses(history: &[Clue], digits: usize, pool: &str) -> Deduction {
    let candidates = get_remaining_candidates(history, digits, pool);
    let total = candidates.len();
    let pool_chars: Vec<char> = pool.chars().collect();
    
    if total == 0 {
        let mut digit_states = HashMap::new();
        let mut digit_probabilities = HashMap::new();
        for &d in &pool_chars {
            digit_states.insert(d.to_string(), "possible".to_string());
            digit_probabilities.insert(d.to_string(), 0);
        }
        return Deduction {
            digit_states,
            digit_probabilities,
            position_locks: vec![None; digits],
            remaining_count: 0,
        };
    }
    
    let mut digit_counts = HashMap::new();
    for &d in &pool_chars {
        digit_counts.insert(d, 0);
    }
    
    for c in &candidates {
        for char_val in c.chars() {
            if let Some(count) = digit_counts.get_mut(&char_val) {
                *count += 1;
            }
        }
    }
    
    let mut digit_states = HashMap::new();
    let mut digit_probabilities = HashMap::new();
    for (&d, &count) in &digit_counts {
        let prob = ((count as f64 / total as f64) * 100.0).round() as u8;
        digit_probabilities.insert(d.to_string(), prob);
        
        let state = if prob == 0 {
            "eliminated"
        } else if prob == 100 {
            "confirmed"
        } else {
            "possible"
        };
        digit_states.insert(d.to_string(), state.to_string());
    }
    
    let mut position_locks = vec![None; digits];
    for i in 0..digits {
        let mut chars_at_i = HashSet::new();
        for c in &candidates {
            if let Some(ch) = c.chars().nth(i) {
                chars_at_i.insert(ch);
            }
        }
        if chars_at_i.len() == 1 {
            let locked_char = chars_at_i.into_iter().next().unwrap();
            position_locks[i] = Some(locked_char.to_string());
        }
    }
    
    Deduction {
        digit_states,
        digit_probabilities,
        position_locks,
        remaining_count: total,
    }
}

// Helper: Real-time Analyzer
fn analyze_pending_guess(pending_guess: &str, history: &[Clue], digits: usize, pool: &str) -> AnalysisResult {
    let current_deduction = deduce_digit_statuses(history, digits, pool);
    let remaining_before = current_deduction.remaining_count;

    // 1. Basic formatting checks
    if pending_guess.is_empty() {
        return AnalysisResult {
            status: "incomplete".to_string(),
            reason: format!("請輸入 {} 個不同的數字開始分析喔！", digits),
            warnings: vec![],
            remaining_count: remaining_before,
        };
    }
    
    if !pending_guess.chars().all(|c| c.is_ascii_digit()) {
        return AnalysisResult {
            status: "error".to_string(),
            reason: "輸入必須全部是數字喔！".to_string(),
            warnings: vec![],
            remaining_count: remaining_before,
        };
    }
    
    if pending_guess.len() != digits {
        return AnalysisResult {
            status: "incomplete".to_string(),
            reason: format!("目前輸入了 {} 個數字，還差 {} 個！", pending_guess.len(), digits - pending_guess.len()),
            warnings: vec![],
            remaining_count: remaining_before,
        };
    }
    
    let unique_chars: HashSet<char> = pending_guess.chars().collect();
    if unique_chars.len() != digits {
        return AnalysisResult {
            status: "error".to_string(),
            reason: "數字不能重複喔！請檢查看看。".to_string(),
            warnings: vec![],
            remaining_count: remaining_before,
        };
    }

    // Check pool bounds
    let invalid_digits: Vec<char> = pending_guess.chars().filter(|c| !pool.contains(*c)).collect();
    if !invalid_digits.is_empty() {
        if invalid_digits.contains(&'0') && !pool.contains('0') {
            return AnalysisResult {
                status: "error".to_string(),
                reason: "⚠️ 注意：這個版本不包含數字 '0' 喔！請輸入 1-9 的數字。".to_string(),
                warnings: vec![],
                remaining_count: remaining_before,
            };
        }
        let invalid_strs: Vec<String> = invalid_digits.iter().map(|c| c.to_string()).collect();
        return AnalysisResult {
            status: "error".to_string(),
            reason: format!("⚠️ 輸入包含無效數字：{}", invalid_strs.join(", ")),
            warnings: vec![],
            remaining_count: remaining_before,
        };
    }

    // 2. Check logical warnings
    let mut warnings = Vec::new();
    
    // Warning A: Re-using eliminated digits (prob = 0%)
    let mut eliminated_used = Vec::new();
    for ch in pending_guess.chars() {
        if let Some(state) = current_deduction.digit_states.get(&ch.to_string()) {
            if state == "eliminated" {
                eliminated_used.push(ch.to_string());
            }
        }
    }
    if !eliminated_used.is_empty() {
        warnings.push(format!("數字 '{}' 已經確定不在密碼中囉！", eliminated_used.join(", ")));
    }
    
    // Warning B: Violating position locks
    for (i, lock_char) in current_deduction.position_locks.iter().enumerate() {
        if let Some(locked) = lock_char {
            if let Some(guess_char) = pending_guess.chars().nth(i) {
                if guess_char.to_string() != *locked {
                    warnings.push(format!("第 {} 位已經確定是 '{}'，但你填了 '{}'。", i + 1, locked, guess_char));
                }
            }
        }
    }
    
    // Warning C: Repeated guess
    for (idx, entry) in history.iter().enumerate() {
        if entry.guess == pending_guess {
            warnings.push(format!("你已經在第 {} 次猜測過 '{}' 囉！", idx + 1, pending_guess));
            break;
        }
    }

    if !warnings.is_empty() {
        let bullet_warnings: Vec<String> = warnings.iter().map(|w| format!("• {}", w)).collect();
        let reason = format!("⚠️ 注意邏輯漏洞喔：\n{}", bullet_warnings.join("\n"));
        return AnalysisResult {
            status: "warning".to_string(),
            reason,
            warnings,
            remaining_count: remaining_before,
        };
    }

    // 3. Candidate vs. Exploratory classification
    let remaining_candidates = get_remaining_candidates(history, digits, pool);
    let is_candidate = remaining_candidates.contains(&pending_guess.to_string());

    if is_candidate {
        let reason = format!(
            "🌟 完美的候選者！這個數字完全符合目前所有的線索！\n它有可能就是真正的密碼喔。目前符合所有線索的答案還剩下 {} 種組合。",
            remaining_before
        );
        AnalysisResult {
            status: "valid".to_string(),
            reason,
            warnings: vec![],
            remaining_count: remaining_before,
        }
    } else {
        // Find the first contradicting clue in history
        let mut contradicting_clue_index = None;
        let mut contradiction_detail = None;
        for (idx, entry) in history.iter().enumerate() {
            let (calc_a, calc_b) = calculate_ab(&pending_guess, &entry.guess);
            if (calc_a, calc_b) != (entry.a, entry.b) {
                contradicting_clue_index = Some(idx + 1);
                contradiction_detail = Some((entry.guess.clone(), entry.a, entry.b, calc_a, calc_b));
                break;
            }
        }

        let mut reason = format!(
            "💡 聰明的探索！雖然選取的數字機率都不為 0，但 '{}' 這個特定排列組合不可能是答案喔。\n",
            pending_guess
        );
        if let Some((past_guess, past_a, past_b, calc_a, calc_b)) = contradiction_detail {
            reason += &format!(
                "**原因**：因為第 {} 次猜測的 '{}' 提示為 {}A{}B。\n但若答案為 '{}'，則 '{}' 應該會是 {}A{}B，這與線索衝突。\n",
                contradicting_clue_index.unwrap(),
                past_guess,
                past_a,
                past_b,
                pending_guess,
                past_guess,
                calc_a,
                calc_b
            );
        }
        reason += &format!("不過這依然是一個非常好的探索性猜測，可以用來探測數字的分佈喔！目前符合所有線索的答案剩餘 {} 種組合。", remaining_before);

        AnalysisResult {
            status: "exploratory".to_string(),
            reason,
            warnings: vec![],
            remaining_count: remaining_before,
        }
    }
}

// Helper: Secret generation
fn generate_random_secret(digits: usize, pool: &str) -> String {
    let mut chars: Vec<char> = pool.chars().collect();
    let mut rng = rand::thread_rng();
    chars.shuffle(&mut rng);
    chars.into_iter().take(digits).collect()
}

// IPC COMMANDS
#[tauri::command]
fn start_game(digits: u8, state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let digits = digits as usize;
    let pool = if digits == 3 { "123456789" } else { "0123456789" };
    let secret = generate_random_secret(digits, pool);
    
    let mut game_guard = state.0.lock().map_err(|e| e.to_string())?;
    *game_guard = Some(GameState {
        secret: secret.clone(),
        digits,
        pool: pool.to_string(),
        history: vec![],
    });
    
    let deduction = deduce_digit_statuses(&[], digits, pool);
    
    Ok(serde_json::json!({
        "status": "started",
        "digits": digits,
        "pool": pool,
        "message": format!("新遊戲開始囉！神秘的 {} 位數已經產生了，快來猜猜看吧！", digits),
        "remaining_count": deduction.remaining_count,
        "deduction": deduction
    }))
}

#[tauri::command]
fn analyze_guess(guess: String, state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let game_guard = state.0.lock().map_err(|e| e.to_string())?;
    let game = game_guard.as_ref().ok_or("Game not started")?;
    
    let analysis = analyze_pending_guess(&guess, &game.history, game.digits, &game.pool);
    let deduction = deduce_digit_statuses(&game.history, game.digits, &game.pool);
    
    Ok(serde_json::json!({
        "analysis": analysis,
        "deduction": deduction
    }))
}

#[tauri::command]
fn submit_guess(guess: String, state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut game_guard = state.0.lock().map_err(|e| e.to_string())?;
    let game = game_guard.as_mut().ok_or("Game not started")?;
    
    // 1. Validate guess again
    let validation = analyze_pending_guess(&guess, &game.history, game.digits, &game.pool);
    if validation.status == "error" || validation.status == "incomplete" {
        return Err(validation.reason);
    }
    
    // 2. Calculate A/B score
    let (a, b) = calculate_ab(&game.secret, &guess);
    
    // 3. Add to history
    let new_clue = Clue { guess: guess.clone(), a, b };
    game.history.push(new_clue);
    
    // 4. Get new deduction state after submitting
    let deduction = deduce_digit_statuses(&game.history, game.digits, &game.pool);
    
    let won = a as usize == game.digits;
    let mut response_data = serde_json::json!({
        "status": "submitted",
        "guess": guess,
        "a": a,
        "b": b,
        "won": won,
        "history": game.history,
        "deduction": deduction
    });
    
    if won {
        response_data["secret"] = serde_json::json!(game.secret);
    }
    
    Ok(response_data)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState(Mutex::new(None)))
        .invoke_handler(tauri::generate_handler![start_game, analyze_guess, submit_guess])
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// RUST UNIT TESTS
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_ab() {
        assert_eq!(calculate_ab("1234", "1234"), (4, 0));
        assert_eq!(calculate_ab("1234", "4321"), (0, 4));
        assert_eq!(calculate_ab("1234", "1356"), (1, 1));
        assert_eq!(calculate_ab("1234", "5678"), (0, 0));
    }

    #[test]
    fn test_candidates_generator() {
        let c4 = generate_all_candidates(4, "0123456789");
        assert_eq!(c4.len(), 5040);
        
        let c3 = generate_all_candidates(3, "123456789");
        assert_eq!(c3.len(), 504);
    }

    #[test]
    fn test_filtering() {
        let history = vec![Clue { guess: "123".to_string(), a: 0, b: 0 }];
        let candidates = get_remaining_candidates(&history, 3, "123456789");
        assert_eq!(candidates.len(), 120); // 6 * 5 * 4 = 120
    }
}
