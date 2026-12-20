mod libro;
mod nnue;
mod ricerca;
mod ripetizione;
mod valutazione;

use ricerca::cerca_con_tempo;
use ripetizione::{chiave, quante_volte};
use shakmaty::CastlingMode;
use shakmaty::EnPassantMode;
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{Chess, Color, Position};
use std::io::{self, BufRead};

// Il programma legge i comandi UCI dall'input, uno per riga, e risponde con println!.
fn main() {
    let stdin = io::stdin();
    let mut pos = Chess::default();
    // Le impronte di tutte le posizioni della partita, per le ripetizioni.
    let mut storia: Vec<u64> = Vec::new();
    // Il libro si carica una volta sola, all'avvio.
    let aperture = libro::carica(&percorso_libro());
    // Le opzioni UCI. La NNUE è spenta di default.
    let mut usa_nnue = false;
    // La rete caricata. Senza rete resta None.
    let mut rete: Option<nnue::Rete> = None;

    for riga in stdin.lock().lines() {
        let riga = riga.unwrap();
        if riga == "uci" {
            println!("id name Kłak v2.0.0");
            println!("id author Daniele Marpino");
            println!("option name UseNNUE type check default false");
            println!("option name EvalFile type string default <empty>");
            println!("uciok");
        } else if riga == "isready" {
            println!("readyok");
        } else if riga.starts_with("position") {
            // Per ora solo "position startpos moves ..."; position fen non c'è ancora.
            let parole: Vec<&str> = riga.split_whitespace().collect();
            // Si riparte sempre dalla posizione iniziale e si rigiocano tutte le mosse.
            pos = Chess::default();
            storia.clear();
            storia.push(chiave(&pos));
            if parole.len() > 3 {
                for testo in &parole[3..] {
                    // Una mossa scritta male non deve chiudere il motore.
                    let uci: UciMove = match testo.parse() {
                        Ok(u) => u,
                        Err(_) => {
                            println!("info string mossa non valida: {}", testo);
                            break;
                        }
                    };

                    // La mossa deve anche essere legale in questa posizione.
                    let m = match uci.to_move(&pos) {
                        Ok(mossa) => mossa,
                        Err(_) => break,
                    };
                    // Qui la mossa è già controllata, quindi unwrap non può fallire.
                    pos = pos.play(m).unwrap();
                    storia.push(chiave(&pos));
                }
            };
        } else if riga.starts_with("go") {
            let parole: Vec<&str> = riga.split_whitespace().collect();
            // Il tempo che interessa è quello di chi muove.
            let nome = if pos.turn() == Color::White {
                "wtime"
            } else {
                "btime"
            };
            // Senza nessun dato sul tempo si cerca per 2 secondi.
            let mut secondi = 2.0;
            let nome_inc = if pos.turn() == Color::White {
                "winc"
            } else {
                "binc"
            };
            if let Some(ms) = leggi_numero(&parole, "movetime") {
                // Con movetime si usa solo metà del tempo dato.
                secondi = ms / 2000.0;
            } else if let Some(tempo) = leggi_numero(&parole, nome) {
                let incremento = leggi_numero(&parole, nome_inc).unwrap_or(0.0);
                // Un ventesimo del tempo rimasto più metà dell'incremento,
                // ma mai più della metà del tempo rimasto.
                secondi = (tempo / 20000.0 + incremento / 2000.0).min(tempo / 2000.0);
            }
            // Prima si guarda il libro, se non c'è la posizione si cerca.
            if let Some(mossa) = libro::scegli(&libro::mosse_libro(&aperture, &pos)) {
                println!("info string libro {}", mossa);
                println!("bestmove {}", mossa);
            } else {
                // La rete si usa solo se l'opzione è accesa e la rete è stata caricata.
                let rete_attiva = if usa_nnue { rete.as_ref() } else { None };
                let migliore = cerca_con_tempo(&pos, secondi, &mut storia, rete_attiva);
                match migliore {
                    Some(m) => println!("bestmove {}", m.to_uci(CastlingMode::Standard)),
                    // nessuna mossa (matto o stallo): 0000 vuol dire "nessuna mossa" in UCI
                    None => println!("bestmove 0000"),
                }
            }
        // Da qui in poi i comandi servono solo a me per fare le prove.
        } else if riga.starts_with("setoption") {
            let parole: Vec<&str> = riga.split_whitespace().collect();
            // Formato: setoption name NOME value VALORE. Il valore può avere spazi.
            if parole.len() >= 5 {
                let nome = parole[2];
                let valore = parole[4..].join(" ");
                if nome == "UseNNUE" {
                    usa_nnue = valore == "true";
                } else if nome == "EvalFile" {
                    // Si prova a leggere il file: se non va, il motore resta acceso e senza rete.
                    rete = nnue::leggi_rete(&valore);
                    if rete.is_some() {
                        println!("info string rete caricata");
                    } else {
                        println!("info string rete non caricata: {}", valore);
                    }
                }
                println!("info string opzione {} = {}", nome, valore);
            }
        } else if riga == "nnue" {
            if let Some(r) = &rete {
                let acc = nnue::crea_accumulatori(r, &pos);
                println!(
                    "nnue {} {}",
                    nnue::valuta_nnue(r, &pos),
                    nnue::valuta_da_accumulatori(r, &acc, pos.turn())
                );
            } else {
                println!("nessuna rete caricata");
            }
        } else if riga == "debug" {
            println!("{:?} {}", pos.turn(), pos.legal_moves().len());
        } else if riga == "chiave" {
            println!("{}", chiave(&pos));
        } else if riga == "ripetizioni" {
            println!(
                "posizioni {} ripetuta {} volte",
                storia.len(),
                quante_volte(&storia, chiave(&pos))
            );
        } else if riga == "libro" {
            println!("posizioni: {}", aperture.len());
            println!(
                "{:?}",
                aperture.get("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq")
            );
            println!("{:?}", libro::mosse_libro(&aperture, &pos));
            println!("{:?}", libro::scegli(&libro::mosse_libro(&aperture, &pos)));
        } else if riga == "fen" {
            // le prime 3 parti del FEN, la chiave che usa il libro
            let testo = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
            let parole: Vec<&str> = testo.split_whitespace().collect();
            println!("{}", parole[..3].join(" "));
        } else if riga == "quit" {
            break;
        }
    }
}

// Cerca una parola (per esempio "wtime") nel comando e dà il numero che la segue.
// Se la parola manca o dopo non c'è un numero, dà None.
fn leggi_numero(parole: &Vec<&str>, nome: &str) -> Option<f64> {
    if let Some(posto) = parole.iter().position(|&p| p == nome) {
        if let Some(testo) = parole.get(posto + 1) {
            if let Ok(numero) = testo.parse::<f64>() {
                return Some(numero);
            }
        }
    }
    None
}

// Il libro si cerca nella cartella dell'eseguibile; se non si riesce
// a sapere dov'è, si prova con il nome semplice nella cartella corrente.
fn percorso_libro() -> String {
    match std::env::current_exe() {
        Ok(exe) => match exe.parent() {
            Some(cartella) => cartella.join("libro.bin").to_string_lossy().to_string(),
            None => "libro.bin".to_string(),
        },
        Err(_) => "libro.bin".to_string(),
    }
}
