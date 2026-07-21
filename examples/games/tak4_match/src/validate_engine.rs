//! Transition Kernel Equivalence Test
//!
//! Validates tak4_full_semantics.kleis against Tiltak by checking:
//! 1. BIDIRECTIONAL legal move set equality for every generated state
//! 2. EXHAUSTIVE successor state equality for every legal action
//!
//! Uses Kleis theory-mcp to evaluate predicates directly.

use board_game_traits::{Color, Position as PositionTrait};
use pgn_traits::PgnPosition;
use rand::prelude::*;
use serde_json::{json, Value};
use tiltak::position::{ExpMove, Move, Piece, Position, Role, Square, Direction};

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write as IoWrite};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

const KLEIS_THEORY: &str = "/Users/eatik_1/git/cee/kleis/examples/games/tak4_full_semantics.kleis";
const KLEIS_BIN: &str = "/Users/eatik_1/bin/kleis";

static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

// ==========================================================================
// MCP CLIENT
// ==========================================================================

struct TheoryMcpClient {
    child: Child,
    stdin: std::process::ChildStdin,
    reader: BufReader<std::process::ChildStdout>,
}

impl TheoryMcpClient {
    fn start() -> Self {
        let kleis_root = "/Users/eatik_1/git/cee/kleis";
        let mut child = Command::new(KLEIS_BIN)
            .args(["theory-mcp"])
            .current_dir(kleis_root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("Failed to spawn kleis theory-mcp");

        let stdin = child.stdin.take().expect("Failed to get stdin");
        let stdout = child.stdout.take().expect("Failed to get stdout");
        let reader = BufReader::new(stdout);

        let mut client = Self { child, stdin, reader };

        client.send_and_receive(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "validate_engine", "version": "0.2.0" }
            }
        }));

        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        let msg = serde_json::to_string(&notif).unwrap();
        writeln!(client.stdin, "{}", msg).unwrap();
        client.stdin.flush().unwrap();

        client
    }

    fn load_theory(&mut self) {
        let resp = self.call_tool("load_theory", json!({
            "imports": [KLEIS_THEORY]
        }));
        let text = self.extract_text(&resp).unwrap_or_default();
        eprintln!("[mcp] load_theory: {}", &text[..text.len().min(100)]);
    }

    fn reset_and_load(&mut self) {
        let resp = self.call_tool("load_theory", json!({
            "imports": [KLEIS_THEORY]
        }));
        let _text = self.extract_text(&resp).unwrap_or_default();
    }

    fn evaluate(&mut self, expression: &str) -> Option<String> {
        let start = std::time::Instant::now();
        let resp = self.call_tool("evaluate", json!({
            "expression": expression
        }));
        let elapsed = start.elapsed();
        if elapsed.as_secs() >= 5 {
            eprintln!("  [SLOW QUERY] {:.1}s: {}", elapsed.as_secs_f64(),
                &expression[..expression.len().min(120)]);
        }
        self.extract_text(&resp)
    }

    fn submit_structure(&mut self, kleis: &str) -> Option<String> {
        let start = std::time::Instant::now();
        let resp = self.call_tool("submit_structure", json!({
            "kleis": kleis
        }));
        let elapsed = start.elapsed();
        if elapsed.as_secs() >= 5 {
            eprintln!("  [SLOW SUBMIT] {:.1}s ({} bytes)", elapsed.as_secs_f64(), kleis.len());
        }
        self.extract_text(&resp)
    }

    fn call_tool(&mut self, name: &str, arguments: Value) -> Value {
        let id = REQUEST_ID.fetch_add(1, Ordering::Relaxed);
        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": arguments
            }
        });
        self.send_and_receive(&request)
    }

    fn send_and_receive(&mut self, request: &Value) -> Value {
        let msg = serde_json::to_string(request).unwrap();
        writeln!(self.stdin, "{}", msg).unwrap();
        self.stdin.flush().unwrap();

        let mut line = String::new();
        loop {
            line.clear();
            match self.reader.read_line(&mut line) {
                Ok(0) => return json!({"error": "EOF"}),
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() { continue; }
                    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                        if val.get("id").is_some() {
                            return val;
                        }
                    }
                }
                Err(e) => return json!({"error": format!("{}", e)}),
            }
        }
    }

    fn extract_text(&self, response: &Value) -> Option<String> {
        response
            .get("result")
            .and_then(|r| r.get("content"))
            .and_then(|c| c.as_array())
            .and_then(|arr| arr.first())
            .and_then(|item| item.get("text"))
            .and_then(|t| t.as_str())
            .map(|s| s.to_string())
    }
}

impl Drop for TheoryMcpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

// ==========================================================================
// COORDINATE CONVERSION
// ==========================================================================
// Kleis: cell = file*4 + rank_idx, rank_idx 0 = South (bottom)
// Tiltak: sq = file*4 + (3 - rank_idx), index 0 = North (top)

fn kleis_to_tiltak(cell: usize) -> usize {
    let file = cell / 4;
    let rank = cell % 4;
    file * 4 + (3 - rank)
}

fn tiltak_to_kleis(sq_idx: usize) -> usize {
    kleis_to_tiltak(sq_idx)
}

// ==========================================================================
// BOARD STATE SERIALIZATION (full stacks + zero-above-depth)
// ==========================================================================

fn piece_to_code(p: Piece) -> i32 {
    match p {
        Piece::WhiteFlat => 1,
        Piece::BlackFlat => 2,
        Piece::WhiteWall => 3,
        Piece::BlackWall => 4,
        Piece::WhiteCap | Piece::BlackCap =>
            panic!("Capstone encountered in 4x4 Tak — not supported"),
    }
}

fn encode_full_state(pos: &Position<4>, ply: u32) -> String {
    let mut axioms = Vec::new();

    for cell in 0..16usize {
        let sq = Square::<4>::from_u8(kleis_to_tiltak(cell) as u8);
        let height = pos.stack_heights()[sq] as usize;

        axioms.push(format!("    axiom d{} : depth({}) = {}", cell, cell, height));

        if height > 0 {
            let stack = pos.get_stack(sq);
            // Tiltak: get(0) = bottom, get(h-1) = top
            // Kleis: stack(c, 0) = top, stack(c, h-1) = bottom
            for i in 0..height {
                let tiltak_idx = (height - 1 - i) as u8;
                if let Some(p) = stack.get(tiltak_idx) {
                    axioms.push(format!("    axiom stk_{}_{} : stack({}, {}) = {}",
                        cell, i, cell, i, piece_to_code(p)));
                }
            }
        }

        // Explicitly assert zero above depth (all levels up to 30)
        for i in height..30 {
            axioms.push(format!("    axiom z_{}_{} : stack({}, {}) = 0", cell, i, cell, i));
        }
    }

    let white_reserve = pos.white_reserves_left();
    let black_reserve = pos.black_reserves_left();
    axioms.push(format!("    axiom rw : reserve(1) = {}", white_reserve));
    axioms.push(format!("    axiom rb : reserve(2) = {}", black_reserve));

    let to_move = if pos.side_to_move() == Color::White { 1 } else { 2 };
    axioms.push(format!("    axiom tm : to_move(0) = {}", to_move));
    axioms.push(format!("    axiom pl : ply_count(0) = {}", ply));

    format!("structure CurrentBoard {{\n{}\n}}", axioms.join("\n"))
}

// ==========================================================================
// TILTAK MOVE → KLEIS ACTION PARAMETERS
// ==========================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum KleisAction {
    Placement { cell: usize, piece: i32 },
    Spread { src: usize, dir: usize, k: usize, d1: usize, d2: usize, d3: usize, d4: usize },
}

fn tiltak_dir_to_kleis(d: Direction) -> usize {
    match d {
        Direction::North => 0,
        Direction::South => 1,
        Direction::East => 2,
        Direction::West => 3,
    }
}

fn tiltak_move_to_kleis_action(pos: &Position<4>, mv: &Move<4>) -> KleisAction {
    match mv.expand() {
        ExpMove::Place(role, sq) => {
            let cell = tiltak_to_kleis(sq.into_inner() as usize);
            let color_to_place = if pos.half_moves_played() > 1 {
                pos.side_to_move()
            } else {
                !pos.side_to_move()
            };
            let piece = match (role, color_to_place) {
                (Role::Flat, Color::White) => 1,
                (Role::Flat, Color::Black) => 2,
                (Role::Wall, Color::White) => 3,
                (Role::Wall, Color::Black) => 4,
                (Role::Cap, _) => panic!("Capstone placement in 4x4 — not supported"),
            };
            KleisAction::Placement { cell, piece }
        }
        ExpMove::Move(sq, dir, stack_movement) => {
            let src = tiltak_to_kleis(sq.into_inner() as usize);
            let kleis_dir = tiltak_dir_to_kleis(dir);

            let movements: Vec<_> = stack_movement.into_iter().collect();
            let total_pickup = movements[0].pieces_to_take as usize;

            // Tiltak encoding: first element = total pickup,
            // subsequent elements = pieces REMAINING in hand after that step.
            // drops[j] = held_before - remaining_after = pieces deposited at step j+1.
            let mut drops = [0usize; 4];
            let mut held = total_pickup;
            for i in 1..movements.len() {
                drops[i - 1] = held - movements[i].pieces_to_take as usize;
                held = movements[i].pieces_to_take as usize;
            }
            drops[movements.len() - 1] = held;

            KleisAction::Spread {
                src,
                dir: kleis_dir,
                k: total_pickup,
                d1: drops[0],
                d2: drops[1],
                d3: drops[2],
                d4: drops[3],
            }
        }
    }
}

// ==========================================================================
// FULL KLEIS ACTION DOMAIN ENUMERATION
// ==========================================================================

fn enumerate_all_kleis_actions(pos: &Position<4>, ply: u32) -> Vec<KleisAction> {
    let mut actions = Vec::new();

    // All placements: 16 cells × 4 piece codes
    for cell in 0..16 {
        for piece in 1..=4i32 {
            actions.push(KleisAction::Placement { cell, piece });
        }
    }

    // All spreads (only if ply >= 2)
    if ply >= 2 {
        for src in 0..16usize {
            let sq = Square::<4>::from_u8(kleis_to_tiltak(src) as u8);
            let height = pos.stack_heights()[sq] as usize;
            if height == 0 { continue; }

            for dir in 0..4usize {
                let max_k = height.min(4);
                for k in 1..=max_k {
                    // Enumerate all drop compositions that sum to k with prefix continuity
                    for d1 in 1..=k {
                        let rem1 = k - d1;
                        if rem1 == 0 {
                            actions.push(KleisAction::Spread { src, dir, k, d1, d2: 0, d3: 0, d4: 0 });
                        } else {
                            for d2 in 1..=rem1 {
                                let rem2 = rem1 - d2;
                                if rem2 == 0 {
                                    actions.push(KleisAction::Spread { src, dir, k, d1, d2, d3: 0, d4: 0 });
                                } else {
                                    for d3 in 1..=rem2 {
                                        let d4 = rem2 - d3;
                                        if d4 == 0 {
                                            actions.push(KleisAction::Spread { src, dir, k, d1, d2, d3, d4: 0 });
                                        } else {
                                            actions.push(KleisAction::Spread { src, dir, k, d1, d2, d3, d4 });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    actions
}

// ==========================================================================
// KLEIS EVALUATION HELPERS
// ==========================================================================

#[derive(Debug)]
enum EvalResult {
    True,
    False,
    Inconclusive(String),
}

fn eval_bool(client: &mut TheoryMcpClient, expr: &str) -> EvalResult {
    let query = format!("∃(d__ : ℤ). d__ = 0 ∧ {}", expr);
    match client.evaluate(&query) {
        Some(result) => {
            if result.contains("VERIFIED") || result.contains("✅") {
                EvalResult::True
            } else if result.contains("DISPROVED") || result.contains("❌") {
                EvalResult::False
            } else {
                EvalResult::Inconclusive(result[..result.len().min(120)].to_string())
            }
        }
        None => EvalResult::Inconclusive("No response from MCP".to_string()),
    }
}

fn eval_int_matches(client: &mut TheoryMcpClient, expr: &str, expected: i64) -> EvalResult {
    let query = format!("∃(d__ : ℤ). d__ = 0 ∧ {} = {}", expr, expected);
    match client.evaluate(&query) {
        Some(result) => {
            if result.contains("VERIFIED") || result.contains("✅") {
                EvalResult::True
            } else if result.contains("DISPROVED") || result.contains("❌") {
                EvalResult::False
            } else {
                EvalResult::Inconclusive(result[..result.len().min(120)].to_string())
            }
        }
        None => EvalResult::Inconclusive("No response from MCP".to_string()),
    }
}

// ==========================================================================
// LEGALITY CHECKS
// ==========================================================================

fn check_action_legal(client: &mut TheoryMcpClient, action: &KleisAction) -> EvalResult {
    let expr = match action {
        KleisAction::Placement { cell, piece } =>
            format!("legal_placement({}, {})", cell, piece),
        KleisAction::Spread { src, dir, k, d1, d2, d3, d4 } =>
            format!("legal_spread({}, {}, {}, {}, {}, {}, {})", src, dir, k, d1, d2, d3, d4),
    };
    eval_bool(client, &expr)
}

// ==========================================================================
// AFTER-STATE CHECKS
// ==========================================================================

fn check_after_depth(
    client: &mut TheoryMcpClient,
    action: &KleisAction,
    query_cell: usize,
    expected: i64,
) -> EvalResult {
    let expr = match action {
        KleisAction::Placement { cell, piece } =>
            format!("ap_depth({}, {}, {})", query_cell, cell, piece),
        KleisAction::Spread { src, dir, k, d1, d2, d3, d4 } =>
            format!("as_depth({}, {}, {}, {}, {}, {}, {}, {})",
                query_cell, src, dir, k, d1, d2, d3, d4),
    };
    eval_int_matches(client, &expr, expected)
}

fn check_after_stack(
    client: &mut TheoryMcpClient,
    action: &KleisAction,
    query_cell: usize,
    query_idx: usize,
    expected: i64,
) -> EvalResult {
    let expr = match action {
        KleisAction::Placement { cell, piece } =>
            format!("ap_stack({}, {}, {}, {})", query_cell, query_idx, cell, piece),
        KleisAction::Spread { src, dir, k, d1, d2, d3, d4 } =>
            format!("as_stack({}, {}, {}, {}, {}, {}, {}, {}, {})",
                query_cell, query_idx, src, dir, k, d1, d2, d3, d4),
    };
    eval_int_matches(client, &expr, expected)
}

fn check_after_reserve(
    client: &mut TheoryMcpClient,
    action: &KleisAction,
    player: i32,
    expected: i64,
) -> EvalResult {
    let expr = match action {
        KleisAction::Placement { cell: _, piece } =>
            format!("ap_reserve({}, {})", player, piece),
        KleisAction::Spread { .. } =>
            format!("reserve({})", player),
    };
    eval_int_matches(client, &expr, expected)
}

fn check_after_ply(client: &mut TheoryMcpClient, action: &KleisAction, expected: i64) -> EvalResult {
    let expr = match action {
        KleisAction::Placement { .. } => "ap_ply(0)".to_string(),
        KleisAction::Spread { .. } => "ap_ply(0)".to_string(),
    };
    eval_int_matches(client, &expr, expected)
}

fn check_after_to_move(client: &mut TheoryMcpClient, action: &KleisAction, expected: i64) -> EvalResult {
    let expr = match action {
        KleisAction::Placement { .. } => "ap_to_move(0)".to_string(),
        KleisAction::Spread { .. } => "ap_to_move(0)".to_string(),
    };
    eval_int_matches(client, &expr, expected)
}

// ==========================================================================
// VALIDATION STATS — all counters, including inconclusives
// ==========================================================================

struct ValidationStats {
    states_tested: u32,
    legal_moves_checked: u32,
    legal_mismatches: u32,
    legal_inconclusives: u32,
    false_positives: u32,
    after_cells_checked: u32,
    after_mismatches: u32,
    after_inconclusives: u32,
    submission_errors: u32,
}

impl ValidationStats {
    fn new() -> Self {
        Self {
            states_tested: 0,
            legal_moves_checked: 0,
            legal_mismatches: 0,
            legal_inconclusives: 0,
            false_positives: 0,
            after_cells_checked: 0,
            after_mismatches: 0,
            after_inconclusives: 0,
            submission_errors: 0,
        }
    }

    fn has_failures(&self) -> bool {
        self.legal_mismatches > 0
            || self.legal_inconclusives > 0
            || self.false_positives > 0
            || self.after_mismatches > 0
            || self.after_inconclusives > 0
            || self.submission_errors > 0
    }
}

// ==========================================================================
// MAIN VALIDATION LOOP
// ==========================================================================

fn validate_state(
    client: &mut TheoryMcpClient,
    pos: &Position<4>,
    ply: u32,
    stats: &mut ValidationStats,
    check_after: bool,
) {
    stats.states_tested += 1;

    // 1. Reset session and load theory
    client.reset_and_load();

    // 2. Serialize full state
    let board_kleis = encode_full_state(pos, ply);
    match client.submit_structure(&board_kleis) {
        Some(resp) => {
            if resp.contains("Error") || resp.contains("error") {
                eprintln!("  [FATAL] submit_structure failed: {}", &resp[..resp.len().min(200)]);
                stats.submission_errors += 1;
                return;
            }
        }
        None => {
            eprintln!("  [FATAL] submit_structure: no response");
            stats.submission_errors += 1;
            return;
        }
    }

    // 3. Get Tiltak legal moves and convert to KleisActions
    let mut tiltak_legal = Vec::new();
    pos.generate_moves(&mut tiltak_legal);

    let tiltak_action_set: HashSet<KleisAction> = tiltak_legal.iter()
        .map(|mv| tiltak_move_to_kleis_action(pos, mv))
        .collect();

    // 4. DIRECTION A: Check each Tiltak-legal action in Kleis (false negatives)
    for action in &tiltak_action_set {
        stats.legal_moves_checked += 1;
        match check_action_legal(client, action) {
            EvalResult::True => {}
            EvalResult::False => {
                stats.legal_mismatches += 1;
                eprintln!("  [MISMATCH] ply={} | FALSE NEGATIVE: Tiltak legal, Kleis illegal: {:?}",
                    ply, action);
            }
            EvalResult::Inconclusive(msg) => {
                stats.legal_inconclusives += 1;
                eprintln!("  [INCONCLUSIVE] ply={} | {:?}: {}", ply, action, msg);
            }
        }
    }

    // 5. DIRECTION B: Enumerate full Kleis action domain, check for false positives
    let all_kleis_actions = enumerate_all_kleis_actions(pos, ply);
    for action in &all_kleis_actions {
        if tiltak_action_set.contains(action) {
            continue; // already verified in direction A
        }
        stats.legal_moves_checked += 1;
        match check_action_legal(client, action) {
            EvalResult::False => {} // correctly rejected
            EvalResult::True => {
                stats.false_positives += 1;
                eprintln!("  [MISMATCH] ply={} | FALSE POSITIVE: Kleis legal, Tiltak illegal: {:?}",
                    ply, action);
            }
            EvalResult::Inconclusive(msg) => {
                stats.legal_inconclusives += 1;
                eprintln!("  [INCONCLUSIVE] ply={} | {:?}: {}", ply, action, msg);
            }
        }
    }

    // 6. Check After for ALL legal moves (exhaustive)
    if check_after {
        let tiltak_actions_vec: Vec<KleisAction> = tiltak_legal.iter()
            .map(|mv| tiltak_move_to_kleis_action(pos, mv))
            .collect();

        for (i, action) in tiltak_actions_vec.iter().enumerate() {
            let mv = &tiltak_legal[i];

            // Apply move in Tiltak
            let mut pos_after = pos.clone();
            pos_after.do_move(mv.clone());

            // Check depth and stack for all 16 cells
            for cell in 0..16usize {
                let sq = Square::<4>::from_u8(kleis_to_tiltak(cell) as u8);
                let expected_depth = pos_after.stack_heights()[sq] as i64;

                stats.after_cells_checked += 1;
                match check_after_depth(client, action, cell, expected_depth) {
                    EvalResult::True => {}
                    EvalResult::False => {
                        stats.after_mismatches += 1;
                        eprintln!("  [AFTER MISMATCH] ply={} action={:?} cell={}: depth expected={}",
                            ply, action, cell, expected_depth);
                    }
                    EvalResult::Inconclusive(msg) => {
                        stats.after_inconclusives += 1;
                        eprintln!("  [AFTER INCONCLUSIVE] ply={} cell={} depth: {}", ply, cell, msg);
                    }
                }

                // Check stack contents for cells with non-zero depth
                if expected_depth > 0 {
                    let stack_after = pos_after.get_stack(sq);
                    let h = expected_depth as usize;
                    for idx in 0..h {
                        let tiltak_idx = (h - 1 - idx) as u8;
                        if let Some(p) = stack_after.get(tiltak_idx) {
                            let expected_piece = piece_to_code(p) as i64;
                            stats.after_cells_checked += 1;
                            match check_after_stack(client, action, cell, idx, expected_piece) {
                                EvalResult::True => {}
                                EvalResult::False => {
                                    stats.after_mismatches += 1;
                                    eprintln!("  [AFTER MISMATCH] ply={} action={:?} cell={} idx={}: stack expected={}",
                                        ply, action, cell, idx, expected_piece);
                                }
                                EvalResult::Inconclusive(msg) => {
                                    stats.after_inconclusives += 1;
                                    eprintln!("  [AFTER INCONCLUSIVE] ply={} cell={} idx={}: {}",
                                        ply, cell, idx, msg);
                                }
                            }
                        }
                    }
                }
            }

            // Check reserve changes
            let w_reserve_after = pos_after.white_reserves_left() as i64;
            let b_reserve_after = pos_after.black_reserves_left() as i64;
            stats.after_cells_checked += 2;
            match check_after_reserve(client, action, 1, w_reserve_after) {
                EvalResult::True => {}
                EvalResult::False => {
                    stats.after_mismatches += 1;
                    eprintln!("  [AFTER MISMATCH] ply={} action={:?}: reserve(1) expected={}",
                        ply, action, w_reserve_after);
                }
                EvalResult::Inconclusive(msg) => {
                    stats.after_inconclusives += 1;
                    eprintln!("  [AFTER INCONCLUSIVE] reserve(1): {}", msg);
                }
            }
            match check_after_reserve(client, action, 2, b_reserve_after) {
                EvalResult::True => {}
                EvalResult::False => {
                    stats.after_mismatches += 1;
                    eprintln!("  [AFTER MISMATCH] ply={} action={:?}: reserve(2) expected={}",
                        ply, action, b_reserve_after);
                }
                EvalResult::Inconclusive(msg) => {
                    stats.after_inconclusives += 1;
                    eprintln!("  [AFTER INCONCLUSIVE] reserve(2): {}", msg);
                }
            }

            // Check ply and to_move (only for placements — spreads use same ap_ply/ap_to_move)
            let expected_ply = (ply + 1) as i64;
            let expected_to_move = if pos_after.side_to_move() == Color::White { 1i64 } else { 2 };
            stats.after_cells_checked += 2;
            match check_after_ply(client, action, expected_ply) {
                EvalResult::True => {}
                EvalResult::False => {
                    stats.after_mismatches += 1;
                    eprintln!("  [AFTER MISMATCH] ply={} action={:?}: ap_ply expected={}",
                        ply, action, expected_ply);
                }
                EvalResult::Inconclusive(msg) => {
                    stats.after_inconclusives += 1;
                    eprintln!("  [AFTER INCONCLUSIVE] ap_ply: {}", msg);
                }
            }
            match check_after_to_move(client, action, expected_to_move) {
                EvalResult::True => {}
                EvalResult::False => {
                    stats.after_mismatches += 1;
                    eprintln!("  [AFTER MISMATCH] ply={} action={:?}: ap_to_move expected={}",
                        ply, action, expected_to_move);
                }
                EvalResult::Inconclusive(msg) => {
                    stats.after_inconclusives += 1;
                    eprintln!("  [AFTER INCONCLUSIVE] ap_to_move: {}", msg);
                }
            }

            // Check global material invariant on BOTH sides
            // Tiltak side (sanity)
            let total_material: i64 = (0..16).map(|c| {
                let sq = Square::<4>::from_u8(kleis_to_tiltak(c as usize) as u8);
                pos_after.stack_heights()[sq] as i64
            }).sum::<i64>() + w_reserve_after + b_reserve_after;
            assert_eq!(total_material, 30,
                "Tiltak material invariant violated at ply={} action={:?}", ply, action);

            // Kleis side: verify Σ after_depth(c) + after_reserve(1) + after_reserve(2) = 30
            let kleis_invariant_expr = match action {
                KleisAction::Placement { cell, piece } => format!(
                    "ap_depth(0, {cell}, {piece}) + ap_depth(1, {cell}, {piece}) + \
                     ap_depth(2, {cell}, {piece}) + ap_depth(3, {cell}, {piece}) + \
                     ap_depth(4, {cell}, {piece}) + ap_depth(5, {cell}, {piece}) + \
                     ap_depth(6, {cell}, {piece}) + ap_depth(7, {cell}, {piece}) + \
                     ap_depth(8, {cell}, {piece}) + ap_depth(9, {cell}, {piece}) + \
                     ap_depth(10, {cell}, {piece}) + ap_depth(11, {cell}, {piece}) + \
                     ap_depth(12, {cell}, {piece}) + ap_depth(13, {cell}, {piece}) + \
                     ap_depth(14, {cell}, {piece}) + ap_depth(15, {cell}, {piece}) + \
                     ap_reserve(1, {piece}) + ap_reserve(2, {piece})"),
                KleisAction::Spread { src, dir, k, d1, d2, d3, d4 } => format!(
                    "as_depth(0, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(1, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(2, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(3, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(4, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(5, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(6, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(7, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(8, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(9, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(10, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(11, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(12, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(13, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(14, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     as_depth(15, {src}, {dir}, {k}, {d1}, {d2}, {d3}, {d4}) + \
                     reserve(1) + reserve(2)"),
            };
            stats.after_cells_checked += 1;
            match eval_int_matches(client, &kleis_invariant_expr, 30) {
                EvalResult::True => {}
                EvalResult::False => {
                    stats.after_mismatches += 1;
                    eprintln!("  [AFTER MISMATCH] ply={} action={:?}: Kleis material invariant ≠ 30",
                        ply, action);
                }
                EvalResult::Inconclusive(msg) => {
                    stats.after_inconclusives += 1;
                    eprintln!("  [AFTER INCONCLUSIVE] material invariant: {}", msg);
                }
            }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("random");

    if mode == "targeted" {
        let start: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
        let end: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(usize::MAX);
        run_targeted_spread_suite(start, end);
    } else {
        run_random_games(&args);
    }
}

// ==========================================================================
// TARGETED SPREAD SUITE
// ==========================================================================
// Constructs specific positions that exercise:
//   - pickup 1 through 4
//   - drop patterns: (k), (1,k-1), (1,1,k-2), (1,1,1,1)
//   - nonempty destinations
//   - source exhausted vs retained
//   - all four directions
//   - walls blocking paths
//   - mixed-color stacks

fn play_ptn(moves: &[&str]) -> (Position<4>, u32) {
    use pgn_traits::PgnPosition;
    let mut pos = Position::<4>::default();
    let mut ply = 0u32;
    for ptn in moves {
        let mv = pos.move_from_san(ptn).unwrap_or_else(|_| panic!("Invalid PTN: {}", ptn));
        pos.do_move(mv);
        ply += 1;
    }
    (pos, ply)
}

fn run_targeted_spread_suite(start: usize, end: usize) {
    println!("================================================================");
    println!("  Tak 4x4 Transition Kernel — TARGETED SPREAD SUITE");
    println!("  Theory: tak4_full_semantics.kleis");
    println!("  Reference: Tiltak engine");
    println!("================================================================");
    println!();

    eprintln!("[mcp] Starting kleis theory-mcp...");
    let mut client = TheoryMcpClient::start();
    client.load_theory();
    eprintln!("[mcp] Session ready");

    let mut stats = ValidationStats::new();

    // Each scenario: (description, PTN moves to reach the state)
    let scenarios: Vec<(&str, Vec<&str>)> = vec![
        // --- Pickup 1, single drop, each direction ---
        ("pickup 1 North",
         vec!["a1", "a2", "a1+", "b1"]),  // White on a1, spread North
        ("pickup 1 South (from a2)",
         vec!["a2", "a1", "a2-", "b1"]),  // White on a2, spread South
        ("pickup 1 East",
         vec!["a1", "b1", "a1>", "a2"]),  // White on a1, spread East
        ("pickup 1 West (from b1)",
         vec!["b1", "a1", "b1<", "a2"]),  // White on b1, spread West

        // --- Pickup 2, patterns (2) and (1,1) ---
        ("pickup 2 drop (2) — stack builds",
         vec!["a1", "a2", "a3", "a4", "a3-", "b1"]),  // stack(a2)=[W,B], spread a2 South drop (2)
        ("pickup 2 drop (1,1) — two destinations",
         vec!["a1", "a2", "a3", "a4", "a3-", "b1", "2a2-"]),  // pickup 2 from a2, drop (1,1) going South

        // --- Pickup 3, patterns (3), (1,2), (2,1), (1,1,1) ---
        ("pickup 3 stacked — build 3-high",
         vec!["a1", "b1", "a2", "b2", "a3", "b3",
              "a1>", "a2>", "b1+"]),  // builds stacks via spreads, then validate
        ("pickup 3 multi-drop",
         vec!["a1", "b1", "c1", "a2", "b2", "c2",
              "a1>", "c1<", "2b1>"]),  // stack at b1, then multi-spread

        // --- Pickup 4 (max carry) ---
        ("pickup 4 — max carry build",
         vec!["a1", "b1", "c1", "d1", "a2", "b2",
              "c2", "d2", "a1>", "b2<", "c1<", "d1<",
              "3b1>"]),  // builds 4-high and spreads

        // --- Nonempty destinations ---
        ("spread onto occupied cell",
         vec!["a1", "a2", "b1", "b2", "a1>"]),  // a1 spreads East onto b1 which has a piece

        // --- Source exhausted vs retained ---
        ("source exhausted (pickup = depth)",
         vec!["a1", "b1", "a2", "b2", "a1>", "c1",
              "b1>"]),  // b1 has depth 2, pickup 2 exhausts it
        ("source retained (pickup < depth)",
         vec!["a1", "b1", "a2", "b2", "a1>", "c1",
              "b1+"]),  // pickup 1 from depth-2, source retains

        // --- Wall placement and wall-blocked spread ---
        ("wall on board — placement",
         vec!["a1", "b1", "Sa2"]),  // White wall at a2
        ("wall blocks spread path",
         vec!["a1", "b1", "Sa2", "c1", "a3", "d1"]),  // wall at a2 blocks North spread from a1

        // --- Mixed-color stacks ---
        ("mixed-color stack (opponent captured)",
         vec!["a1", "a2", "b1", "b2", "a2-"]),  // Black a2 spreads South onto White a1 → mixed stack
        ("spread from mixed stack",
         vec!["a1", "a2", "b1", "b2", "a2-", "c1",
              "a1+"]),  // spread from the mixed stack at a1

        // --- Deep game (many pieces placed, multiple stacks) ---
        ("mid-game complex position",
         vec!["a1", "b1", "c1", "d1", "a2", "b2",
              "c2", "d2", "a3", "b3", "c3", "d3",
              "a4", "b4"]),  // 14 pieces placed, various stacks possible
    ];

    let actual_end = end.min(scenarios.len());
    for (i, (desc, moves)) in scenarios.iter().enumerate() {
        if i < start || i >= actual_end { continue; }
        eprint!("  [{}/{}] {} ... ", i + 1, scenarios.len(), desc);

        match std::panic::catch_unwind(|| play_ptn(moves)) {
            Ok((pos, ply)) => {
                validate_state(&mut client, &pos, ply, &mut stats, true);
                eprintln!("ok");
            }
            Err(_) => {
                eprintln!("SKIP (invalid PTN sequence)");
            }
        }
    }

    println!();
    println!("================================================================");
    println!("RESULTS (Targeted Spread Suite):");
    println!("  Scenarios tested:        {}", stats.states_tested);
    println!("  Legal moves checked:     {}", stats.legal_moves_checked);
    println!("  Legal mismatches:        {}", stats.legal_mismatches);
    println!("  Legal inconclusives:     {}", stats.legal_inconclusives);
    println!("  False positives:         {}", stats.false_positives);
    println!("  After cells checked:     {}", stats.after_cells_checked);
    println!("  After mismatches:        {}", stats.after_mismatches);
    println!("  After inconclusives:     {}", stats.after_inconclusives);
    println!("  Submission errors:       {}", stats.submission_errors);
    println!("================================================================");

    if stats.has_failures() {
        println!("FAILED:");
        if stats.legal_mismatches > 0 { println!("  - {} legal mismatches (false negatives)", stats.legal_mismatches); }
        if stats.false_positives > 0 { println!("  - {} false positives (Kleis over-legal)", stats.false_positives); }
        if stats.legal_inconclusives > 0 { println!("  - {} legal inconclusives", stats.legal_inconclusives); }
        if stats.after_mismatches > 0 { println!("  - {} after mismatches", stats.after_mismatches); }
        if stats.after_inconclusives > 0 { println!("  - {} after inconclusives", stats.after_inconclusives); }
        if stats.submission_errors > 0 { println!("  - {} submission errors", stats.submission_errors); }
        std::process::exit(1);
    } else {
        println!("PASSED: Zero mismatches, zero inconclusives, zero errors");
    }
}

// ==========================================================================
// RANDOM GAME MODE (original)
// ==========================================================================

fn run_random_games(args: &[String]) {
    println!("================================================================");
    println!("  Tak 4x4 Transition Kernel Equivalence Test (v2)");
    println!("  Theory: tak4_full_semantics.kleis");
    println!("  Reference: Tiltak engine");
    println!("  Mode: BIDIRECTIONAL legality + EXHAUSTIVE After");
    println!("================================================================");

    let num_games: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let max_ply: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let check_after: bool = args.get(3).map(|s| s == "after").unwrap_or(false);

    println!("Settings: {} games, max {} ply, after_check={}",
        num_games, max_ply, check_after);
    println!();

    eprintln!("[mcp] Starting kleis theory-mcp...");
    let mut client = TheoryMcpClient::start();
    client.load_theory();
    eprintln!("[mcp] Session ready");

    let mut rng = StdRng::seed_from_u64(42);
    let mut stats = ValidationStats::new();

    for game in 0..num_games {
        let mut pos = Position::<4>::default();
        let mut ply = 0u32;

        eprint!("Game {}/{}: ", game + 1, num_games);

        while pos.game_result().is_none() && ply < max_ply {
            validate_state(&mut client, &pos, ply, &mut stats, check_after);

            let mut legal = Vec::new();
            pos.generate_moves(&mut legal);
            if legal.is_empty() { break; }

            let mv = legal[rng.gen_range(0..legal.len())].clone();
            pos.do_move(mv);
            ply += 1;
        }

        eprintln!("{} plies", ply);
    }

    println!();
    println!("================================================================");
    println!("RESULTS:");
    println!("  States tested:           {}", stats.states_tested);
    println!("  Legal moves checked:     {}", stats.legal_moves_checked);
    println!("  Legal mismatches:        {}", stats.legal_mismatches);
    println!("  Legal inconclusives:     {}", stats.legal_inconclusives);
    println!("  False positives:         {}", stats.false_positives);
    if check_after {
        println!("  After cells checked:     {}", stats.after_cells_checked);
        println!("  After mismatches:        {}", stats.after_mismatches);
        println!("  After inconclusives:     {}", stats.after_inconclusives);
    }
    println!("  Submission errors:       {}", stats.submission_errors);
    println!("================================================================");

    if stats.has_failures() {
        println!("FAILED:");
        if stats.legal_mismatches > 0 { println!("  - {} legal mismatches (false negatives)", stats.legal_mismatches); }
        if stats.false_positives > 0 { println!("  - {} false positives (Kleis over-legal)", stats.false_positives); }
        if stats.legal_inconclusives > 0 { println!("  - {} legal inconclusives", stats.legal_inconclusives); }
        if stats.after_mismatches > 0 { println!("  - {} after mismatches", stats.after_mismatches); }
        if stats.after_inconclusives > 0 { println!("  - {} after inconclusives", stats.after_inconclusives); }
        if stats.submission_errors > 0 { println!("  - {} submission errors", stats.submission_errors); }
        std::process::exit(1);
    } else {
        println!("PASSED: Zero mismatches, zero inconclusives, zero errors");
    }
}
