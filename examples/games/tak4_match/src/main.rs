//! Kleis-native Tak player (4x4): MCP-backed Rust bridge to Tiltak.
//!
//! Strategy lives in Kleis (tak4_knowledge.kleis).
//! This bridge communicates with a persistent `kleis theory-mcp` subprocess
//! over JSON-RPC 2.0 (stdio), keeping the evaluator warm across plies.
//!
//! compute_move_4 returns: cell index (0..15) for flat stone placement.
//! 4x4 Tak has no capstones.

use board_game_traits::{Color, GameResult, Position as PositionTrait};
use pgn_traits::PgnPosition;
use serde_json::{json, Value};
use tiltak::position::{ExpMove, Move, Piece, Position, Role, Square, Direction};
use tiltak::search;

use std::io::{BufRead, BufReader, Write as IoWrite};
use std::fs::OpenOptions;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

const KLEIS_FILE: &str = "/Users/eatik_1/git/cee/kleis/examples/games/tak4_bellman_player.kleis";
const BOOK_FILE: &str = "/Users/eatik_1/git/cee/kleis/examples/games/tak4_opening_book.kleis";
const KLEIS_BIN: &str = "/Users/eatik_1/bin/kleis";

// ==========================================================================
// JSON-RPC 2.0 CLIENT FOR KLEIS THEORY MCP
// ==========================================================================

static REQUEST_ID: AtomicU64 = AtomicU64::new(1);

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
            .stderr(Stdio::inherit())
            .spawn()
            .expect("Failed to spawn kleis theory-mcp");

        let stdin = child.stdin.take().expect("Failed to get stdin");
        let stdout = child.stdout.take().expect("Failed to get stdout");
        let reader = BufReader::new(stdout);

        let mut client = Self { child, stdin, reader };

        // MCP initialization handshake
        client.send_and_receive(&json!({
            "jsonrpc": "2.0",
            "id": 0,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "tak4_match", "version": "0.1.0" }
            }
        }));

        // Send initialized notification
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
            "imports": [KLEIS_FILE, BOOK_FILE]
        }));
        eprintln!("[mcp] load_theory: {}", resp);
    }

    fn evaluate(&mut self, expression: &str) -> Option<String> {
        let resp = self.call_tool("evaluate", json!({
            "expression": expression
        }));
        self.extract_text(&resp)
    }

    fn submit_structure(&mut self, kleis: &str) -> Option<String> {
        let resp = self.call_tool("submit_structure", json!({
            "kleis": kleis
        }));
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
                Ok(0) => {
                    eprintln!("[mcp] EOF from theory-mcp");
                    return json!({"error": "EOF"});
                }
                Ok(_) => {
                    let trimmed = line.trim();
                    if trimmed.is_empty() {
                        continue;
                    }
                    if let Ok(val) = serde_json::from_str::<Value>(trimmed) {
                        if val.get("id").is_some() {
                            return val;
                        }
                        // Skip notifications (no id field)
                    }
                }
                Err(e) => {
                    eprintln!("[mcp] read error: {}", e);
                    return json!({"error": format!("{}", e)});
                }
            }
        }
    }

    fn extract_text(&self, response: &Value) -> Option<String> {
        // MCP tool responses: {"result": {"content": [{"type": "text", "text": "..."}]}}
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
// Same formula converts both directions (involution).

fn kleis_to_tiltak(cell: usize) -> usize {
    let file = cell / 4;
    let rank = cell % 4;
    file * 4 + (3 - rank)
}

fn tiltak_to_kleis(sq_idx: usize) -> usize {
    kleis_to_tiltak(sq_idx) // same involution
}

fn move_to_kleis_encoding(mv: &Move<4>) -> i64 {
    match mv.expand() {
        ExpMove::Place(role, sq) => {
            let kleis_cell = tiltak_to_kleis(sq.into_inner() as usize);
            if role == Role::Wall {
                kleis_cell as i64 + 2000
            } else {
                kleis_cell as i64
            }
        }
        ExpMove::Move(sq, dir, sm) => {
            let src_tiltak = sq.into_inner() as usize;
            let src_kleis = tiltak_to_kleis(src_tiltak);
            let offset: i32 = match dir {
                Direction::North => -1,
                Direction::South => 1,
                Direction::West => -4,
                Direction::East => 4,
            };
            let steps = sm.len();
            let tgt_tiltak = (src_tiltak as i32 + offset * steps as i32) as usize;
            let tgt_kleis = tiltak_to_kleis(tgt_tiltak);
            (src_kleis * 100 + tgt_kleis) as i64
        }
    }
}

// ==========================================================================
// STATE ENCODING: Position<4> → surface[16] for Kleis
// ==========================================================================

fn encode_surface(pos: &Position<4>) -> [i8; 16] {
    let mut surface = [0i8; 16];
    for kleis_cell in 0..16 {
        let sq = Square::<4>::from_u8(kleis_to_tiltak(kleis_cell) as u8);
        surface[kleis_cell] = match pos.top_stones()[sq] {
            None => 0,
            Some(Piece::WhiteFlat) => 1,
            Some(Piece::WhiteWall) => 2,
            Some(Piece::WhiteCap) => 3,
            Some(Piece::BlackFlat) => -1,
            Some(Piece::BlackWall) => -2,
            Some(Piece::BlackCap) => -3,
        };
    }
    surface
}

fn encode_heights(pos: &Position<4>) -> [u8; 16] {
    let mut heights = [0u8; 16];
    let sh = pos.stack_heights();
    for kleis_cell in 0..16 {
        let sq = Square::<4>::from_u8(kleis_to_tiltak(kleis_cell) as u8);
        heights[kleis_cell] = sh[sq];
    }
    heights
}

fn encode_second(pos: &Position<4>) -> [i8; 16] {
    let mut second = [0i8; 16];
    for kleis_cell in 0..16 {
        let sq = Square::<4>::from_u8(kleis_to_tiltak(kleis_cell) as u8);
        let stack = pos.get_stack(sq);
        if stack.len() >= 2 {
            second[kleis_cell] = match stack.get(stack.len() - 2) {
                Some(Piece::WhiteFlat) | Some(Piece::WhiteWall) | Some(Piece::WhiteCap) => 1,
                Some(Piece::BlackFlat) | Some(Piece::BlackWall) | Some(Piece::BlackCap) => -1,
                None => 0,
            };
        }
    }
    second
}

fn to_kleis_list(arr: &[i8; 16]) -> String {
    let elems: Vec<String> = arr.iter().map(|&v| v.to_string()).collect();
    format!("[{}]", elems.join(","))
}

fn to_kleis_list_u8(arr: &[u8; 16]) -> String {
    let elems: Vec<String> = arr.iter().map(|&v| v.to_string()).collect();
    format!("[{}]", elems.join(","))
}

// ==========================================================================
// KLEIS INVOCATION VIA MCP
// ==========================================================================

fn load_book() -> Vec<([i8; 16], i64)> {
    let content = match std::fs::read_to_string(BOOK_FILE) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let mut surfaces: Vec<[i8; 16]> = Vec::new();
    let mut moves: Vec<i64> = Vec::new();
    let mut in_surfaces = false;
    let mut in_moves = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("define book_surfaces") { in_surfaces = true; continue; }
        if trimmed.starts_with("define book_moves") { in_moves = true; in_surfaces = false; continue; }
        if trimmed.starts_with("define book_lookup") { break; }

        if in_surfaces {
            if let Some(start) = trimmed.find('[') {
                if let Some(end) = trimmed.find(']') {
                    let nums: Vec<i8> = trimmed[start+1..end].split(',')
                        .filter_map(|s| s.trim().parse().ok())
                        .collect();
                    if nums.len() == 16 {
                        let mut arr = [0i8; 16];
                        arr.copy_from_slice(&nums);
                        surfaces.push(arr);
                    }
                }
            }
        }
        if in_moves && trimmed != "]" && !trimmed.is_empty() {
            let num_str = trimmed.split(|c: char| c == ',' || c == ' ').next().unwrap_or("");
            if let Ok(n) = num_str.parse::<i64>() {
                moves.push(n);
            }
        }
    }

    surfaces.into_iter().zip(moves).collect()
}

fn book_lookup(book: &[([i8; 16], i64)], pos: &Position<4>) -> Option<usize> {
    let surface = encode_surface(pos);
    for (book_surface, book_move) in book {
        if *book_surface == surface {
            return if *book_move >= 0 { Some(*book_move as usize) } else { None };
        }
    }
    None
}

fn kleis_compute_move(
    client: &mut TheoryMcpClient,
    book: &[([i8; 16], i64)],
    pos: &Position<4>,
    color: i8,
    half_moves: u32,
) -> Option<usize> {
    // Try opening book first (Rust-side, since Kleis can't compare lists)
    if let Some(book_result) = book_lookup(book, pos) {
        eprintln!("  [BOOK] hit → {}", book_result);
        return Some(book_result);
    }

    let surface = encode_surface(pos);
    let heights = encode_heights(pos);
    let second = encode_second(pos);

    let expr = format!(
        "compute_move_4({}, {}, {}, {}, {})",
        to_kleis_list(&surface),
        to_kleis_list_u8(&heights),
        to_kleis_list(&second),
        color,
        half_moves
    );

    let result_text = match client.evaluate(&expr) {
        Some(text) => text,
        None => {
            eprintln!("  [ERROR] MCP evaluate returned no text");
            return None;
        }
    };

    // Check for error indicators in response
    if result_text.contains("error") || result_text.contains("Error") || result_text.contains("not legal") {
        eprintln!("  [ERROR] MCP returned error: {}", &result_text[..result_text.len().min(200)]);
        return None;
    }

    let val = match extract_number(&result_text) {
        Some(v) => v,
        None => {
            eprintln!("  [ERROR] could not parse number from MCP response: {}",
                &result_text[..result_text.len().min(200)]);
            return None;
        }
    };
    let cell = val as i64;

    // Sentinel: -100 means no Bellman measure fired (T⁻⁴ didn't trigger)
    if cell == -100 {
        // TODO Phase 2: try Z3 deep levels (T⁻⁵+) via submit_structure
        // For now, fall back to development (best_dev_4)
        let dev_expr = format!(
            "best_dev_4({}, {})",
            to_kleis_list(&surface),
            color
        );
        if let Some(dev_text) = client.evaluate(&dev_expr) {
            if let Some(dev_val) = extract_number(&dev_text) {
                let dev_cell = dev_val as i64;
                if dev_cell >= 0 {
                    return Some(dev_cell as usize);
                }
            }
        }
        return Some(0);
    }

    if cell < 0 {
        eprintln!("  [ERROR] unexpected negative cell={} from Kleis", cell);
        return None;
    }

    Some(cell as usize)
}

fn extract_number(text: &str) -> Option<f64> {
    // Try to find a number in the response text
    // Format is typically: "✅ 7\n\nExpression: ...\nResult: 7"
    for line in text.lines() {
        let line = line.trim();
        // Skip lines starting with "Expression:"
        if line.starts_with("Expression:") {
            continue;
        }
        // Check for "Result: N" pattern
        if let Some(rest) = line.strip_prefix("Result:") {
            if let Ok(v) = rest.trim().parse::<f64>() {
                return Some(v);
            }
        }
        // Check for "✅ N" pattern
        if let Some(rest) = line.strip_prefix("✅") {
            if let Ok(v) = rest.trim().parse::<f64>() {
                return Some(v);
            }
        }
        // Try parsing the whole line as a number
        if let Ok(v) = line.parse::<f64>() {
            return Some(v);
        }
    }
    None
}

// ==========================================================================
// MOVE CONVERSION: Kleis result → legal Tiltak Move<4>
// ==========================================================================
// Result encoding:
//   0..15:    placement at cell
//   src*100 + target: movement (1 piece from src to target)

fn result_to_move(pos: &Position<4>, result: usize) -> Move<4> {
    let mut legal = Vec::new();
    pos.generate_moves(&mut legal);

    if result >= 2000 && result < 2016 {
        // Wall placement (T⁻² defense: stable block)
        let cell = result - 2000;
        let sq = Square::<4>::from_u8(kleis_to_tiltak(cell) as u8);
        let mv = Move::placement(Role::Wall, sq);
        if legal.contains(&mv) {
            return mv;
        }
        let flat = Move::placement(Role::Flat, sq);
        if legal.contains(&flat) {
            eprintln!("  [WARN] wall at cell {} not legal, using flat", cell);
            return flat;
        }
        eprintln!("  [ERROR] neither wall nor flat at cell {} legal!", cell);
    } else if result < 16 {
        let sq = Square::<4>::from_u8(kleis_to_tiltak(result) as u8);
        let mv = Move::placement(Role::Flat, sq);
        if legal.contains(&mv) {
            return mv;
        }
        let wall = Move::placement(Role::Wall, sq);
        if legal.contains(&wall) {
            return wall;
        }
        eprintln!("  [ERROR] cell {} not legal (flat nor wall)! legal moves: {:?}",
            result, legal.iter().take(5).collect::<Vec<_>>());
    } else {
        // Movement: src*100 + target (both in Kleis coordinates)
        let src_cell = result / 100;
        let tgt_cell = result % 100;
        let src_sq = Square::<4>::from_u8(kleis_to_tiltak(src_cell) as u8);
        let tgt_tiltak = kleis_to_tiltak(tgt_cell);
        let src_tiltak = kleis_to_tiltak(src_cell);

        let diff = tgt_tiltak as i32 - src_tiltak as i32;
        let dir = match diff {
            -1 => Direction::North,
            1 => Direction::South,
            4 => Direction::East,
            -4 => Direction::West,
            _ => {
                eprintln!("  [ERROR] invalid direction diff={} for {}→{}", diff, src_cell, tgt_cell);
                Direction::South
            }
        };

        for mv in &legal {
            match mv.expand() {
                ExpMove::Move(msrc, mdir, ref _sm) => {
                    if msrc == src_sq && mdir == dir {
                        return *mv;
                    }
                }
                _ => {}
            }
        }
        eprintln!("  [ERROR] movement {}→{} not legal!", src_cell, tgt_cell);
    }

    // Fallback: first legal flat placement
    for c in 0..16 {
        let s = Square::<4>::from_u8(c as u8);
        let candidate = Move::placement(Role::Flat, s);
        if legal.contains(&candidate) {
            return candidate;
        }
    }
    legal[0]
}

// ==========================================================================
// GAME LOOP
// ==========================================================================

struct GameRecord {
    result: GameResult,
    all_moves: Vec<([i8; 16], i64)>, // ALL moves from the game (both sides)
}

fn play_single_game(
    client: &mut TheoryMcpClient,
    book: &[([i8; 16], i64)],
    f4_color: Color,
    mcts_nodes: u64,
    game_num: usize,
) -> GameRecord {
    let mut position = Position::<4>::default();
    let mut ply = 0u32;
    let mut all_moves: Vec<([i8; 16], i64)> = Vec::new();

    print!("Game {} (F₄={:?}): ", game_num, f4_color);

    while position.game_result().is_none() {
        ply += 1;
        if ply > 100 {
            return GameRecord { result: GameResult::Draw, all_moves };
        }

        let mv = if position.side_to_move() == f4_color {
            let color_val: i8 = if f4_color == Color::White { 1 } else { -1 };
            let half_moves = ply - 1;

            match kleis_compute_move(client, book, &position, color_val, half_moves) {
                Some(result) => {
                    let surface = encode_surface(&position);
                    eprintln!("  [ply {}] result={} s={:?}", ply, result, surface);
                    result_to_move(&position, result)
                }
                None => {
                    let mut moves = Vec::new();
                    position.generate_moves(&mut moves);
                    moves[0]
                }
            }
        } else {
            // Tiltak's move
            let surface = encode_surface(&position);
            let (best_move, _score) = search::mcts::<4>(position.clone(), mcts_nodes);
            let kleis_mv = move_to_kleis_encoding(&best_move);
            all_moves.push((surface, kleis_mv));
            best_move
        };

        if ply % 2 == 1 {
            print!("{}.", ply / 2 + 1);
        }
        print!("{} ", position.move_to_san(&mv));

        position.do_move(mv);
    }
    println!();

    let result = position.game_result().unwrap();

    let mut empty_cells = 0u32;
    for sq_idx in 0..16u8 {
        let sq = Square::<4>::from_u8(sq_idx);
        if position.top_stones()[sq].is_none() { empty_cells += 1; }
    }
    let win_type = if empty_cells == 0 { "flat_count" } else { "road" };
    eprintln!("  [end] ply={} type={} empty={}", ply, win_type, empty_cells);

    GameRecord { result, all_moves }
}

fn surface_to_kleis_list(surface: &[i8; 16]) -> String {
    let elems: Vec<String> = surface.iter().map(|v| v.to_string()).collect();
    format!("[{}]", elems.join(","))
}

fn append_to_book(tiltak_moves: &[([i8; 16], i64)], game_num: usize) -> usize {
    use std::io::Write;

    // Read existing book to extract surface/move pairs
    let book_content = std::fs::read_to_string(BOOK_FILE).unwrap_or_default();

    // Parse existing entries: extract [..] arrays from book_surfaces, numbers from book_moves
    let mut existing: Vec<([i8; 16], i64)> = Vec::new();

    let mut surfaces_raw: Vec<String> = Vec::new();
    let mut moves_raw: Vec<i64> = Vec::new();

    let mut in_surfaces = false;
    let mut in_moves = false;
    for line in book_content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("define book_surfaces") { in_surfaces = true; continue; }
        if trimmed.starts_with("define book_moves") { in_moves = true; in_surfaces = false; continue; }
        if trimmed.starts_with("define book_lookup") { break; }

        if in_surfaces {
            if let Some(start) = trimmed.find('[') {
                if let Some(end) = trimmed.find(']') {
                    surfaces_raw.push(trimmed[start..=end].to_string());
                }
            }
        }
        if in_moves && trimmed != "]" && !trimmed.is_empty() {
            // Extract number before any comma or comment
            let num_str = trimmed.split(|c: char| c == ',' || c == ' ' || c == '/').next().unwrap_or("");
            if let Ok(n) = num_str.parse::<i64>() {
                moves_raw.push(n);
            }
        }
    }

    // Build existing set for dedup
    let existing_keys: std::collections::HashSet<String> = surfaces_raw.iter().cloned().collect();

    // Filter new moves
    let new_moves: Vec<_> = tiltak_moves.iter()
        .filter(|(surface, _)| !existing_keys.contains(&surface_to_kleis_list(surface)))
        .collect();

    if new_moves.is_empty() {
        return 0;
    }

    // Combine all entries
    let total_size = surfaces_raw.len() + new_moves.len();

    // Write clean book file
    let mut f = std::fs::File::create(BOOK_FILE).expect("cannot write book");
    writeln!(f, "// Tak 4x4 Opening Book — learned from Tiltak ({} positions)", total_size).unwrap();
    writeln!(f).unwrap();
    writeln!(f, "define BOOK_SIZE = {}", total_size).unwrap();
    writeln!(f).unwrap();

    // Write surfaces array
    writeln!(f, "define book_surfaces = [").unwrap();
    let all_surfaces: Vec<String> = surfaces_raw.iter().cloned()
        .chain(new_moves.iter().map(|(s, _)| surface_to_kleis_list(s)))
        .collect();
    for (i, s) in all_surfaces.iter().enumerate() {
        let comma = if i < all_surfaces.len() - 1 { "," } else { "" };
        writeln!(f, "  {}{}", s, comma).unwrap();
    }
    writeln!(f, "]").unwrap();
    writeln!(f).unwrap();

    // Write moves array
    writeln!(f, "define book_moves = [").unwrap();
    let all_moves: Vec<i64> = moves_raw.iter().cloned()
        .chain(new_moves.iter().map(|(_, m)| *m))
        .collect();
    for (i, m) in all_moves.iter().enumerate() {
        let comma = if i < all_moves.len() - 1 { "," } else { "" };
        writeln!(f, "  {}{}", m, comma).unwrap();
    }
    writeln!(f, "]").unwrap();
    writeln!(f).unwrap();

    writeln!(f, "define book_lookup_iter(surface, idx) =").unwrap();
    writeln!(f, "  if idx >= BOOK_SIZE then 0 - 1").unwrap();
    writeln!(f, "  else if nth(book_surfaces, idx) = surface then nth(book_moves, idx)").unwrap();
    writeln!(f, "  else book_lookup_iter(surface, idx + 1)").unwrap();
    writeln!(f).unwrap();
    writeln!(f, "define book_move(surface) = book_lookup_iter(surface, 0)").unwrap();

    new_moves.len()
}

fn play_match(
    client: &mut TheoryMcpClient,
    mcts_nodes: u64,
    games: usize,
) -> (usize, usize, usize) {
    let mut f4_wins = 0;
    let mut tiltak_wins = 0;
    let mut draws = 0;
    let mut book = load_book();
    eprintln!("  [BOOK] loaded {} positions", book.len());

    for game_num in 0..games {
        let f4_color = if game_num % 2 == 0 { Color::White } else { Color::Black };
        let record = play_single_game(client, &book, f4_color, mcts_nodes, game_num + 1);

        let tiltak_won = match record.result {
            GameResult::WhiteWin if f4_color == Color::White => { f4_wins += 1; false },
            GameResult::BlackWin if f4_color == Color::Black => { f4_wins += 1; false },
            GameResult::Draw => { draws += 1; false },
            _ => { tiltak_wins += 1; true },
        };

        println!(
            "  Result: {:?} | Score: F₄ {}-{}-{} Tiltak",
            record.result, f4_wins, draws, tiltak_wins
        );

        if tiltak_won && !record.all_moves.is_empty() {
            let added = append_to_book(&record.all_moves, game_num + 1);
            if added > 0 {
                book = load_book();
                eprintln!("  [LEARN] +{} positions → book (now {} total)", added, book.len());
            }
        }
        println!();
    }

    (f4_wins, draws, tiltak_wins)
}

fn main() {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║  KLEIS-NATIVE TAK 4x4 PLAYER (F₄) vs TILTAK MCTS             ║");
    println!("╠══════════════════════════════════════════════════════════════╣");
    println!("║ Strategy: tak4_knowledge.kleis (Bellman feedback law)        ║");
    println!("║ Backend: kleis theory-mcp (persistent warm session)          ║");
    println!("║ Opponent: Tiltak Monte Carlo Tree Search                     ║");
    println!("╚══════════════════════════════════════════════════════════════╝");
    println!();

    let args: Vec<String> = std::env::args().collect();
    let mcts_nodes: u64 = args.get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);
    let num_games: usize = args.get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(10);

    println!("Settings: Tiltak @ {} nodes/move, {} games", mcts_nodes, num_games);
    println!();

    // Start persistent MCP session
    eprintln!("[mcp] Starting kleis theory-mcp...");
    let mut client = TheoryMcpClient::start();

    eprintln!("[mcp] Loading theory: {}", KLEIS_FILE);
    client.load_theory();
    eprintln!("[mcp] Session ready (warm evaluator)");
    println!();

    let (f4_wins, draws, tiltak_wins) = play_match(&mut client, mcts_nodes, num_games);

    println!("═══════════════════════════════════════");
    println!("FINAL RESULTS ({} games, Tiltak @ {} nodes):", num_games, mcts_nodes);
    println!("  Kleis F₄:    {} wins", f4_wins);
    println!("  Tiltak MCTS: {} wins", tiltak_wins);
    println!("  Draws:       {}", draws);
    println!("═══════════════════════════════════════");
}
