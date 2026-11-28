use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{Chess, EnPassantMode};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

// Legge il file del libro. Ogni riga ha 5 parole pezzi, turno, arrocco,
// en passant, mossa. Come chiave si usano solo le prime 3 ( senza en passant).

pub fn carica(nome_file: &str) -> HashMap<String, Vec<String>> {
    let mut libro: HashMap<String, Vec<String>> = HashMap::new();
    match std::fs::read_to_string(nome_file) {
        Ok(testo) => {
            for riga in testo.lines() {
                let parole: Vec<&str> = riga.split_whitespace().collect();
                // Le righe che non hanno 5 parole si saltano.
                if parole.len() == 5 {
                    let fen = parole[..3].join(" ");
                    // Se la posizione non c'è ancora crea la lista, poi aggiunge la mossa.
                    libro
                        .entry(fen)
                        .or_insert(Vec::new())
                        .push(parole[4].to_string());
                }
            }
        }
        // Se il file manca il libro resta vuoto e il motore gioca lo stesso.
        Err(_) => {}
    }
    libro
}

// Dà le mosse del libro per la posizione, tenendo solo quelle legali.
pub fn mosse_libro(aperture: &HashMap<String, Vec<String>>, pos: &Chess) -> Vec<String> {
    let testo = Fen::from_position(pos, EnPassantMode::Legal).to_string();
    let parole: Vec<&str> = testo.split_whitespace().collect();
    // Stessa chiave di carica: le prime 3 parti del FEN.
    let chiave_libro = parole[..3].join(" ");
    let mut valide: Vec<String> = Vec::new();
    if let Some(lista) = aperture.get(&chiave_libro) {
        for testo_mossa in lista {
            // Controllo prima che sia una mossa scritta bene, poi che sia legale qui.
            if let Ok(uci) = testo_mossa.parse::<UciMove>() {
                if uci.to_move(pos).is_ok() {
                    valide.push(testo_mossa.to_string());
                }
            }
        }
    }
    valide
}

// Sceglie una mossa a caso. Senza mosse dà None e allora il motore cerca.
pub fn scegli(mosse: &Vec<String>) -> Option<String> {
    if mosse.is_empty() {
        return None;
    }
    // Uso i microsecondi: l'orologio di Windows ha passi di 100 ns,
    // con i nanosecondi il resto della divisione verrebbe quasi sempre uguale.
    let microsecondi = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(durata) => durata.subsec_micros(),
        Err(_) => 0,
    };
    let indice = microsecondi as usize % mosse.len();
    Some(mosse[indice].to_string())
}
