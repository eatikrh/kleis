//! Kleis-native Tak player (4x4): minimal Rust bridge to Tiltak.
//!
//! Strategy lives in Kleis (tak4_knowledge.kleis).
//! This bridge encodes board state, calls `kleis eval`, and converts
//! the returned cell index into a legal Tiltak placement.
//!
//! compute_move_4 returns: cell index (0..15) for flat stone placement.
//! 4x4 Tak has no capstones.

use board_game_traits::{Color, GameResult, Position as PositionTrait};
use pgn_traits::PgnPosition;
use tiltak::position::{ExpMove, Move, Piece, Position, Role, Square, Direction};
use tiltak::search;

use std::process::Command;

const KLEIS_FILE: &str = "tak4_knowledge.kleis";
const KLEIS_BIN: &str = "/Users/eatik_1/bin/kleis";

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
// KLEIS INVOCATION
// ==========================================================================

fn kleis_compute_move(pos: &Position<4>, color: i8, half_moves: u32) -> Option<usize> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static FIRST_CALL: AtomicBool = AtomicBool::new(true);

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

    let kleis_dir = std::env::var("KLEIS_DIR")
        .unwrap_or_else(|_| {
            let manifest = env!("CARGO_MANIFEST_DIR");
            format!("{}/..", manifest)
        });

    if FIRST_CALL.swap(false, Ordering::Relaxed) {
        eprintln!("[debug] kleis_dir={}", kleis_dir);
        eprintln!("[debug] expr='{}'", expr);
    }

    let output = Command::new(KLEIS_BIN)
        .arg("eval")
        .arg("-f")
        .arg(KLEIS_FILE)
        .arg(&expr)
        .current_dir(&kleis_dir)
        .output()
        .expect("Failed to invoke kleis binary");

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    if !output.status.success() {
        eprintln!("kleis eval failed (exit {}): stdout='{}' stderr='{}'",
            output.status.code().unwrap_or(-1),
            stdout.trim(), stderr.trim());
        return None;
    }

    let s = stdout.trim();
    let val = s.parse::<f64>().ok()? as usize;
    Some(val)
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

    if result >= 1000 && result < 1016 {
        // Wall placement (T⁻² defense: stable block)
        let cell = result - 1000;
        let sq = Square::<4>::from_u8(kleis_to_tiltak(cell) as u8);
        let mv = Move::placement(Role::Wall, sq);
        if legal.contains(&mv) {
            return mv;
        }
        let flat = Move::placement(Role::Flat, sq);
        if legal.contains(&flat) {
            return flat;
        }
        eprintln!("  [wall] placement at kleis cell {} not legal, fallback", cell);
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
        eprintln!("  [bridge] placement at kleis cell {} not legal, fallback", result);
    } else {
        // Movement: src*100 + target (both in Kleis coordinates)
        let src_cell = result / 100;
        let tgt_cell = result % 100;
        let src_sq = Square::<4>::from_u8(kleis_to_tiltak(src_cell) as u8);
        let tgt_tiltak = kleis_to_tiltak(tgt_cell);
        let src_tiltak = kleis_to_tiltak(src_cell);

        // Direction in Tiltak space: North=-1, South=+1, East=+4, West=-4
        let diff = tgt_tiltak as i32 - src_tiltak as i32;
        let dir = match diff {
            -1 => Direction::North,
            1 => Direction::South,
            4 => Direction::East,
            -4 => Direction::West,
            _ => Direction::South,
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
        eprintln!("  [bridge] movement {} → {} not legal, fallback", src_cell, tgt_cell);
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

fn play_single_game(f4_color: Color, mcts_nodes: u64, game_num: usize) -> GameResult {
    let mut position = Position::<4>::default();
    let mut ply = 0u32;

    print!("Game {} (F₄={:?}): ", game_num, f4_color);

    while position.game_result().is_none() {
        ply += 1;
        if ply > 100 { return GameResult::Draw; }

        let mv = if position.side_to_move() == f4_color {
            let color_val: i8 = if f4_color == Color::White { 1 } else { -1 };
            let half_moves = ply - 1;

            match kleis_compute_move(&position, color_val, half_moves) {
                Some(result) => {
                    if game_num == 1 {
                        let surface = encode_surface(&position);
                        let heights = encode_heights(&position);
                        let second = encode_second(&position);
                        eprintln!("  [ply {}] result={} s={:?} h={:?} sec={:?}",
                            ply, result, surface, heights, second);
                    }
                    result_to_move(&position, result)
                }
                None => {
                    let mut moves = Vec::new();
                    position.generate_moves(&mut moves);
                    moves[0]
                }
            }
        } else {
            let (best_move, _score) = search::mcts::<4>(position.clone(), mcts_nodes);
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

    // Diagnostics: flat counts and win condition type
    let mut white_flats = 0u32;
    let mut black_flats = 0u32;
    let mut empty_cells = 0u32;
    for sq_idx in 0..16u8 {
        let sq = Square::<4>::from_u8(sq_idx);
        match position.top_stones()[sq] {
            Some(Piece::WhiteFlat) => white_flats += 1,
            Some(Piece::BlackFlat) => black_flats += 1,
            None => empty_cells += 1,
            _ => {}
        }
    }

    let win_type = if empty_cells == 0 {
        "flat_count"
    } else {
        "road"
    };

    eprintln!("  [end] ply={} type={} white_flats={} black_flats={} empty={}",
        ply, win_type, white_flats, black_flats, empty_cells);

    result
}

fn play_match(mcts_nodes: u64, games: usize) -> (usize, usize, usize) {
    let mut f4_wins = 0;
    let mut tiltak_wins = 0;
    let mut draws = 0;

    for game_num in 0..games {
        let f4_color = if game_num % 2 == 0 { Color::White } else { Color::Black };
        let result = play_single_game(f4_color, mcts_nodes, game_num + 1);

        match result {
            GameResult::WhiteWin if f4_color == Color::White => f4_wins += 1,
            GameResult::BlackWin if f4_color == Color::Black => f4_wins += 1,
            GameResult::Draw => draws += 1,
            _ => tiltak_wins += 1,
        }

        println!(
            "  Result: {:?} | Score: F₄ {}-{}-{} Tiltak",
            result, f4_wins, draws, tiltak_wins
        );
        println!();
    }

    (f4_wins, draws, tiltak_wins)
}

fn main() {
    println!("╔══════════════════════════════════════════════════════════════╗");
    println!("║  KLEIS-NATIVE TAK 4x4 PLAYER (F₄) vs TILTAK MCTS             ║");
    println!("╠══════════════════════════════════════════════════════════════╣");
    println!("║ Strategy: tak4_knowledge.kleis (Bellman feedback law)        ║");
    println!("║ Actions: flat placements only (no capstones in 4x4)          ║");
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

    let (f4_wins, draws, tiltak_wins) = play_match(mcts_nodes, num_games);

    println!("═══════════════════════════════════════");
    println!("FINAL RESULTS ({} games, Tiltak @ {} nodes):", num_games, mcts_nodes);
    println!("  Kleis F₄:    {} wins", f4_wins);
    println!("  Tiltak MCTS: {} wins", tiltak_wins);
    println!("  Draws:       {}", draws);
    println!("═══════════════════════════════════════");
}
