use shakmaty::zobrist::Zobrist64;
use shakmaty::{Chess, EnPassantMode, Position};

// L'impronta della posizione: un numero a 64 bit che identifica pezzi, turno,
// arrocco ed en passant. Due posizioni uguali hanno lo stesso numero.

pub fn chiave(pos: &Chess) -> u64 {
    // En passant contato solo se la presa è davvero possibile.
    let h = pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal);
    // .0 prende il numero dentro Zobrist64.
    h.0
}

// Conta quante volte un'impronta compare nella storia della partita.
// Serve per riconoscere le ripetizioni (la ricerca ne usa 2 come patta).
pub fn quante_volte(storia: &Vec<u64>, h: u64) -> usize {
    // Filter tiene le impronte uguali a h, count le conta.
    storia.iter().filter(|&&x| x == h).count()
}
