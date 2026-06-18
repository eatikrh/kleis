use board_game_traits::{Color, GameResult, Position as PositionTrait};
use pgn_traits::PgnPosition;
use std::io::Write;
use tiltak::position::{ExpMove, Move, Piece, Position, Role, Square, Direction};
use tiltak::search;

fn tiltak_to_kleis(sq_idx: usize) -> usize {
    let file = sq_idx / 4;
    let rank = sq_idx % 4;
    file * 4 + (3 - rank)
}

fn kleis_to_tiltak(cell: usize) -> usize {
    tiltak_to_kleis(cell)
}

fn move_to_kleis_result(mv: &Move<4>) -> i64 {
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

fn surface_to_kleis_list(surface: &[i8; 16]) -> String {
    let elems: Vec<String> = surface.iter().map(|v| v.to_string()).collect();
    format!("[{}]", elems.join(","))
}

struct GameRecord {
    moves: Vec<([i8; 16], i64, String, bool)>, // surface, kleis_move, ptn, is_expert
    result: Option<GameResult>,
    ply: u32,
}

fn play_game(
    white_nodes: u64,
    black_nodes: u64,
    expert_nodes: u64,
    forced_opening: Option<&[&str]>,
    max_ply: u32,
) -> GameRecord {
    let mut position = Position::<4>::default();
    let mut ply = 0u32;
    let mut moves: Vec<([i8; 16], i64, String, bool)> = Vec::new();

    // Apply forced opening moves (not marked as expert — they're forced)
    if let Some(opening_moves) = forced_opening {
        for ptn_str in opening_moves {
            ply += 1;
            let mv = position.move_from_san(ptn_str).expect("invalid forced opening move");
            let surface = encode_surface(&position);
            let kleis_move = move_to_kleis_result(&mv);
            let ptn = position.move_to_san(&mv);
            moves.push((surface, kleis_move, ptn, false));
            position.do_move(mv);
        }
    }

    while position.game_result().is_none() && ply < max_ply {
        ply += 1;
        let nodes = if position.side_to_move() == Color::White {
            white_nodes
        } else {
            black_nodes
        };
        let is_expert = nodes == expert_nodes;
        let (best_move, score) = search::mcts::<4>(position.clone(), nodes);

        let surface = encode_surface(&position);
        let kleis_move = move_to_kleis_result(&best_move);
        let ptn = position.move_to_san(&best_move);
        moves.push((surface, kleis_move, ptn, is_expert));
        position.do_move(best_move);

        if score > 0.98 || score < 0.02 {
            break;
        }
    }

    GameRecord {
        moves,
        result: position.game_result(),
        ply,
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let white_nodes: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10_000);
    let black_nodes: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let max_ply: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(60);

    eprintln!("╔═══════════════════════════════════════════════════════════╗");
    eprintln!("║  Tiltak Asymmetric Self-Play (4×4)                        ║");
    eprintln!("║  White: {} nodes | Black: {} nodes        ║", white_nodes, black_nodes);
    eprintln!("║  Forced diverse openings × 2 (swap colors)                ║");
    eprintln!("╚═══════════════════════════════════════════════════════════╝");
    eprintln!();

    // 4x4 Tak openings: ply 1 = place opponent's piece anywhere.
    // By swap rule: White places a Black flat, Black places a White flat.
    // We force different ply-1 + ply-2 combinations to get diverse games.
    // Symmetry: corners are equivalent, edges are equivalent, center cells equivalent.
    // Representative openings (ply1 = Black piece placement, ply2 = White piece placement):
    let openings: Vec<(&str, Vec<&str>)> = vec![
        // Corner openings (a1 placed, vary ply 2)
        ("corner→adjacent_corner", vec!["a1", "a4"]),
        ("corner→opposite_corner", vec!["a1", "d4"]),
        ("corner→hug_rank", vec!["a1", "a2"]),
        ("corner→hug_file", vec!["a1", "b1"]),
        ("corner→center", vec!["a1", "b2"]),
        ("corner→far_center", vec!["a1", "c3"]),
        ("corner→edge_mid", vec!["a1", "b4"]),
        ("corner→opp_edge", vec!["a1", "d2"]),
        // Edge openings
        ("edge→center", vec!["a2", "b3"]),
        ("edge→opposite", vec!["a2", "d3"]),
        ("edge→adjacent", vec!["a2", "b2"]),
        // Center openings
        ("center→corner", vec!["b2", "a1"]),
        ("center→center", vec!["b2", "c3"]),
        ("center→edge", vec!["b2", "a3"]),
    ];

    let mut all_book_entries: Vec<([i8; 16], i64, String)> = Vec::new();
    let mut seen_surfaces: std::collections::HashSet<String> = std::collections::HashSet::new();

    let mut game_num = 0;
    let mut white_wins = 0;
    let mut black_wins = 0;
    let mut draws = 0;

    for (name, opening_moves) in &openings {
        // Play each opening twice: once with given asymmetry, once swapped
        for (wn, bn, label) in [(white_nodes, black_nodes, "W-weak"),
                                 (black_nodes, white_nodes, "B-weak")] {
            game_num += 1;
            eprint!("Game {:2} ({} / {}): ", game_num, name, label);

            let opening_refs: Vec<&str> = opening_moves.iter().copied().collect();
            let expert = black_nodes.max(white_nodes);
            let record = play_game(wn, bn, expert, Some(&opening_refs), max_ply);

            // Print moves
            for (i, (_s, _m, ptn, _exp)) in record.moves.iter().enumerate() {
                if i % 2 == 0 { eprint!("{}.", i / 2 + 1); }
                eprint!("{} ", ptn);
            }
            eprintln!();

            match record.result {
                Some(GameResult::WhiteWin) => {
                    eprintln!("  → White wins (ply {})", record.ply);
                    white_wins += 1;
                }
                Some(GameResult::BlackWin) => {
                    eprintln!("  → Black wins (ply {})", record.ply);
                    black_wins += 1;
                }
                Some(GameResult::Draw) => {
                    eprintln!("  → Draw (ply {})", record.ply);
                    draws += 1;
                }
                None => {
                    eprintln!("  → Ongoing after {} plies", record.ply);
                }
            }

            // Collect unique positions — only expert moves
            for (surface, kleis_move, ptn, is_expert) in &record.moves {
                if !is_expert {
                    continue;
                }
                let key = surface_to_kleis_list(surface);
                if !seen_surfaces.contains(&key) {
                    seen_surfaces.insert(key);
                    all_book_entries.push((*surface, *kleis_move, ptn.clone()));
                }
            }
            eprintln!();
        }
    }

    eprintln!("═══════════════════════════════════════");
    eprintln!("RESULTS ({} games):", game_num);
    eprintln!("  White wins: {}", white_wins);
    eprintln!("  Black wins: {}", black_wins);
    eprintln!("  Draws:      {}", draws);
    eprintln!("  Book entries (unique positions): {}", all_book_entries.len());
    eprintln!("═══════════════════════════════════════");

    // Write the opening book
    let out_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../tak4_opening_book.kleis");
    eprintln!("\nWriting book to: {}", out_path);

    let mut f = std::fs::File::create(out_path).expect("cannot create book file");
    writeln!(f, "// Tak 4x4 Opening Book — Tiltak asymmetric self-play ({} positions)", all_book_entries.len()).unwrap();
    writeln!(f, "// White: {} nodes, Black: {} nodes", white_nodes, black_nodes).unwrap();
    writeln!(f).unwrap();
    writeln!(f, "define BOOK_SIZE = {}", all_book_entries.len()).unwrap();
    writeln!(f).unwrap();

    writeln!(f, "define book_surfaces = [").unwrap();
    for (i, (surface, _mv, _ptn)) in all_book_entries.iter().enumerate() {
        let comma = if i < all_book_entries.len() - 1 { "," } else { "" };
        writeln!(f, "  {}{}", surface_to_kleis_list(surface), comma).unwrap();
    }
    writeln!(f, "]").unwrap();
    writeln!(f).unwrap();

    writeln!(f, "define book_moves = [").unwrap();
    for (i, (_surface, mv, _ptn)) in all_book_entries.iter().enumerate() {
        let comma = if i < all_book_entries.len() - 1 { "," } else { "" };
        writeln!(f, "  {}{}", mv, comma).unwrap();
    }
    writeln!(f, "]").unwrap();
    writeln!(f).unwrap();

    writeln!(f, "define book_lookup_iter(surface, idx) =").unwrap();
    writeln!(f, "  if idx >= BOOK_SIZE then 0 - 1").unwrap();
    writeln!(f, "  else if nth(book_surfaces, idx) = surface then nth(book_moves, idx)").unwrap();
    writeln!(f, "  else book_lookup_iter(surface, idx + 1)").unwrap();
    writeln!(f).unwrap();
    writeln!(f, "define book_move(surface) = book_lookup_iter(surface, 0)").unwrap();

    eprintln!("Done. Book written with {} unique positions.", all_book_entries.len());
}
