use crate::nnue::{
    Accumulatori, Rete, accumulatori_dopo, crea_accumulatori, valuta_da_accumulatori, valuta_nnue,
};
use crate::ripetizione::{chiave, quante_volte};
use crate::valutazione::{valore_ruolo, valuta};
use shakmaty::{CastlingMode, Chess, Color, Move, Position, Role};
use std::time::Instant;

// Un numero più grande di qualunque punteggio possibile:
// serve come valore di partenza per alfa e beta.
const INFINITO: i32 = 1000000;
// Punteggio di uno scacco matto. È più grande di qualunque valutazione normale,
// così si capisce subito che un punteggio vicino a questo vuol dire matto.
const MATTO: i32 = 100000;
// Margine di sicurezza per la quiescenza (vedi più sotto).
const DELTA_MARGINE: i32 = 200;

// L'orologio della ricerca: ricorda quando è iniziata e quanto può durare.
struct Orologio {
    inizio: Instant,
    // Tempo massimo in secondi.
    limite: f64,
    // Diventa true quando il tempo è finito: tutta la ricerca si ferma.
    fermo: bool,
    // False alla profondità 1, così c'è sempre almeno una mossa da giocare.
    attivo: bool,
}

// Guarda l'orologio solo ogni 1000 nodi, perché chiedere l'ora costa tempo.
// Se il limite è superato, mette fermo = true.
fn controlla(orologio: &mut Orologio, nodi: u64) {
    if orologio.attivo && nodi % 1000 == 0 {
        if orologio.inizio.elapsed().as_secs_f64() > orologio.limite {
            orologio.fermo = true;
        }
    }
}

// Dà un punteggio alla mossa per decidere l'ordine in cui provarle.
// Le mosse migliori vanno provate per prime: alfa-beta taglia di più.
// Catture: prima chi prende il pezzo più grosso con il pezzo più piccolo
// (per esempio pedone che prende donna). Poi le promozioni. Le altre valgono 0.
fn punteggio_mossa(m: &Move) -> i32 {
    let score = if let Some(victim) = m.capture() {
        let attacker = m.role();
        10000 + valore_ruolo(victim) * 10 - valore_ruolo(attacker)
    } else if m.is_promotion() {
        9000
    } else {
        0
    };
    score
}

fn puo_passare(pos: &Chess, profondita: i32) -> bool {
    let board = pos.board();
    // Pezzi di chi muove, tolti pedoni e re.
    let pezzi = board.by_color(pos.turn()) & !board.pawns() & !board.kings();
    !pos.is_check() && profondita >= 5 && !pezzi.is_empty()
}

// Quiescenza: quando la profondità è finita non si valuta subito.
// Si continuano a guardare solo catture e promozioni, finché la posizione è calma.
// Altrimenti si valuterebbe nel mezzo di uno scambio (per esempio dopo aver
// preso la donna, senza vedere che si viene ripresi).
// Il punteggio è sempre dal punto di vista di chi deve muovere.
fn quiescenza(
    pos: &Chess,
    mut alfa: i32,
    beta: i32,
    q_nodes: &mut u64,
    orologio: &mut Orologio,
    rete: Option<&Rete>,
    acc: Option<&Accumulatori>,
) -> i32 {
    *q_nodes += 1;
    controlla(orologio, *q_nodes);
    if orologio.fermo {
        return 0;
    }

    let in_check = pos.is_check();
    // Valuta() dà bianco meno nero: per il nero si cambia il segno.
    let segno = if pos.turn() == Color::White { 1 } else { -1 };

    let mut stand_pat = 0;
    // "Stand pat" vuol dire "stare fermi": chi muove può anche non catturare,
    // quindi il suo punteggio non può essere peggiore della valutazione della posizione.
    // Sotto scacco invece non si può stare fermi: bisogna parare.
    if !in_check {
        // Con la rete si usa la NNUE, altrimenti la valutazione classica.
        let punti = match (rete, acc) {
            (Some(r), Some(a)) => {
                let veloce = valuta_da_accumulatori(r, a, pos.turn());
                // Solo in debug: il valore incrementale deve essere uguale a quello da zero.
                debug_assert_eq!(veloce, valuta_nnue(r, pos));
                veloce
            }
            _ => valuta(pos),
        };
        stand_pat = segno * punti;
        // Già abbastanza buono da far tagliare l'avversario.
        if stand_pat >= beta {
            return beta;
        }
        if stand_pat > alfa {
            alfa = stand_pat;
        }
    }

    // Conta le mosse davvero provate, serve per riconoscere il matto.
    let mut legal_moves_count = 0;

    // Si tengono solo catture e promozioni; sotto scacco invece tutte le mosse.
    let mut mosse: Vec<Move> = Vec::new();
    for m in pos.legal_moves() {
        if !in_check && !m.is_capture() && !m.is_promotion() {
            continue;
        }
        mosse.push(m);
    }
    // L'ordine di prima: il segno meno mette i punteggi più alti per primi.
    mosse.sort_by_key(|m| -punteggio_mossa(m));
    for m in mosse {
        // Taglio "delta": se anche prendendo il pezzo (più il margine) non si
        // arriva ad alfa, la mossa non può servire e si salta.
        // Non si fa sotto scacco, quindi il conteggio delle mosse resta giusto.
        if !in_check {
            let mut potenziale_guadagno = 0;

            if let Some(victim) = m.capture() {
                potenziale_guadagno += valore_ruolo(victim);
            }

            // una promozione guadagna la differenza tra il nuovo pezzo e il pedone
            if let Some(promoted) = m.promotion() {
                potenziale_guadagno += valore_ruolo(promoted) - valore_ruolo(Role::Pawn);
            }

            if stand_pat + potenziale_guadagno + DELTA_MARGINE <= alfa {
                continue;
            }
        }

        legal_moves_count += 1;
        let dopo = pos.clone().play(m).unwrap();
        let figlio = accumulatori_dopo(rete, acc, pos.turn(), &m);
        // Negamax: il punteggio dell'avversario si cambia di segno,
        // e la finestra (alfa, beta) si gira.
        let valore = -quiescenza(
            &dopo,
            -beta,
            -alfa,
            q_nodes,
            orologio,
            rete,
            figlio.as_ref(),
        );
        // Tempo finito: il risultato non vale più, si esce.
        if orologio.fermo {
            return 0;
        }

        // Taglio beta: l'avversario non lascerebbe mai arrivare qui.
        if valore >= beta {
            return beta;
        }
        if valore > alfa {
            alfa = valore;
        }
    }

    // Sotto scacco e senza nessuna mossa: è matto.
    // Qui non si aggiunge la profondità, come invece fa cerca().
    if in_check && legal_moves_count == 0 {
        return -MATTO;
    }

    alfa
}

// La ricerca alla radice: prova tutte le mosse della posizione di partenza
// e dice quale è la migliore e quanto vale.
// Qui le mosse non sono ordinate: sono pochissime rispetto al resto dell'albero.
fn mossa_migliore(
    pos: &Chess,
    profondita: i32,
    storia: &mut Vec<u64>,
    s_nodes: &mut u64,
    q_nodes: &mut u64,
    orologio: &mut Orologio,
    killer: &mut Vec<Option<Move>>,
    rete: Option<&Rete>,
    acc: Option<&Accumulatori>,
) -> (Option<Move>, i32) {
    let mut alfa = -INFINITO;
    let mut migliore_mossa = None;
    for m in pos.legal_moves() {
        let dopo = pos.clone().play(m).unwrap();
        // Gli accumulatori del figlio: una copia aggiornata con la mossa.
        let figlio = accumulatori_dopo(rete, acc, pos.turn(), &m);
        // La nuova posizione entra nella storia, per riconoscere le ripetizioni.
        storia.push(chiave(&dopo));
        // Beta alla radice è INFINITO: non c'è nessuno da far tagliare.
        let valore = -cerca(
            &dopo,
            profondita - 1,
            -INFINITO,
            -alfa,
            storia,
            s_nodes,
            q_nodes,
            orologio,
            killer,
            false,
            rete,
            figlio.as_ref(),
        );
        // Finita la mossa si toglie la posizione dalla storia.
        storia.pop();
        // Tempo finito: il risultato di questa profondità non serve, si esce.
        if orologio.fermo {
            break;
        }
        if valore > alfa {
            alfa = valore;
            migliore_mossa = Some(m);
        }
    }
    (migliore_mossa, alfa)
}

// Trasforma il punteggio interno nel testo del protocollo UCI.
// Un punteggio vicino a MATTO vuol dire matto: dalla distanza si ricava
// in quante mosse (non mezze mosse). Altrimenti sono centipedoni ("cp").
fn punteggio_uci(punteggio: i32, profondita: i32) -> String {
    if punteggio.abs() >= MATTO {
        // In cerca() il matto vale MATTO più la profondità che restava:
        // più il matto è vicino, più ne restava.
        let rimasta = punteggio.abs() - MATTO;
        let mezze_mosse = profondita - rimasta;
        let mosse = (mezze_mosse + 1) / 2;
        if punteggio > 0 {
            format!("mate {}", mosse)
        } else {
            format!("mate -{}", mosse)
        }
    } else {
        format!("cp {}", punteggio)
    }
}

// La ricerca a tempo (deepening iterativo): si cerca a profondità 1, poi 2, poi 3...
// finché il tempo non basta più. Si tiene sempre la mossa dell'ultima
// profondità finita.
pub fn cerca_con_tempo(
    pos: &Chess,
    secondi: f64,
    storia: &mut Vec<u64>,
    rete: Option<&Rete>,
) -> Option<Move> {
    let inizio = Instant::now();
    let mut s_nodes = 0;
    let mut q_nodes = 0;
    // Gli accumulatori della radice si calcolano da zero, una volta sola.
    let radice = match rete {
        Some(r) => Some(crea_accumulatori(r, pos)),
        None => None,
    };
    let mut migliore = None;
    let mut profondita = 1;
    // Mossa migliore della profondità prima, e quante volte di fila è rimasta uguale.
    let mut precedente: Option<Move> = None;
    let mut stabili = 0;
    // Una mossa killer per ogni profondità (70 posti, la profondità massima è 64).
    let mut killer: Vec<Option<Move>> = vec![None; 70];
    let mut orologio = Orologio {
        inizio: inizio,
        limite: secondi,
        fermo: false,
        attivo: true,
    };
    loop {
        let passati = inizio.elapsed().as_secs_f64();
        // Ogni profondità costa 7-8 volte la precedente. Se è già passato un quarto
        // del tempo, la prossima non finirebbe: meglio non iniziarla.
        // Se la mossa migliore non cambia da 3 profondità, ci si ferma ancora prima (un ottavo).
        let soglia = if stabili >= 3 {
            secondi / 8.0
        } else {
            secondi / 4.0
        };
        // La profondità 1 si fa sempre; oltre 64 ci si ferma comunque.
        if (profondita > 1 && passati > soglia) || profondita > 64 {
            break;
        }

        // Alla profondità 1 l'orologio non può fermare la ricerca.
        orologio.attivo = profondita > 1;
        let (mossa, punteggio) = mossa_migliore(
            pos,
            profondita,
            storia,
            &mut s_nodes,
            &mut q_nodes,
            &mut orologio,
            &mut killer,
            rete,
            radice.as_ref(),
        );
        // Fermati a metà profondità: si butta il risultato e vale quella prima.
        if orologio.fermo {
            break;
        }
        // Per ora la "pv" è solo la mossa migliore, non tutta la linea.
        let pv = match mossa {
            Some(m) => m.to_uci(CastlingMode::Standard).to_string(),
            None => "0000".to_string(),
        };
        migliore = mossa;
        // Mossa stabile: uguale a quella della profondità prima?
        if mossa == precedente {
            stabili = stabili + 1;
        } else {
            stabili = 0;
        }
        precedente = mossa;
        println!(
            "info depth {} score {} nodes {} time {} pv {}",
            profondita,
            punteggio_uci(punteggio, profondita),
            s_nodes + q_nodes,
            (inizio.elapsed().as_secs_f64() * 1000.0) as u64,
            pv
        );
        // Trovato un matto: inutile cercare più a fondo.
        if punteggio.abs() >= MATTO {
            break;
        }
        profondita = profondita + 1;
    }
    println!(
        "info string tempo usato {} ms",
        (inizio.elapsed().as_secs_f64() * 1000.0) as u64
    );
    migliore
}

// La ricerca vera: negamax con alfa-beta.
// Dà il punteggio della posizione dal punto di vista di chi muove.
// Alfa è il minimo che chi muove sa già di poter ottenere, beta è il massimo
// che l'avversario gli lascerebbe ottenere.
// "Fail-hard": il risultato resta sempre tra alfa e beta.
fn cerca(
    pos: &Chess,
    profondita: i32,
    mut alfa: i32,
    beta: i32,
    storia: &mut Vec<u64>,
    s_nodes: &mut u64,
    q_nodes: &mut u64,
    orologio: &mut Orologio,
    killer: &mut Vec<Option<Move>>,
    dopo_nulla: bool,
    rete: Option<&Rete>,
    acc: Option<&Accumulatori>,
) -> i32 {
    *s_nodes += 1;
    controlla(orologio, *s_nodes);
    // Tempo finito: il valore non conta, il chiamante lo butterà.
    if orologio.fermo {
        return 0;
    }
    // L'impronta della posizione di adesso è l'ultima nella storia.
    let h = match storia.last() {
        Some(&x) => x,
        None => 0,
    };
    // Posizione ripetuta: si considera patta (0).
    if quante_volte(storia, h) >= 2 {
        return 0;
    }

    // Profondità finita: si passa alla quiescenza.
    if profondita <= 0 {
        return quiescenza(pos, alfa, beta, q_nodes, orologio, rete, acc);
    }
    let mut mosse = pos.legal_moves();
    // Nessuna mossa: matto se sotto scacco, altrimenti stallo (patta).
    // Il matto vale di più se vicino: più profondità resta, più è vicino alla radice.
    if mosse.is_empty() {
        if pos.is_check() {
            return -MATTO - profondita;
        } else {
            return 0;
        }
    }

    // Mossa nulla: si passa il turno; se anche così si arriva a beta, si taglia.
    if !dopo_nulla && puo_passare(pos, profondita) {
        if let Ok(dopo) = pos.clone().swap_turn() {
            storia.push(chiave(&dopo));
            let valore = -cerca(
                &dopo,
                profondita - 1 - 2,
                -beta,
                -beta + 1,
                storia,
                s_nodes,
                q_nodes,
                orologio,
                killer,
                true,
                rete,
                acc,
            );
            storia.pop();
            if orologio.fermo {
                return 0;
            }
            if valore >= beta {
                return beta;
            }
        }
    }

    // La killer di questa profondità: una mossa tranquilla che ha già causato
    // un taglio. Si prova dopo le catture e le promozioni, prima delle altre.
    // (Si usa la profondità rimasta al posto del livello vero: è una semplificazione.)
    let k = killer[profondita as usize];
    mosse.sort_by_key(|m| {
        let p = punteggio_mossa(m);
        if p == 0 && Some(*m) == k { -5000 } else { -p }
    });

    for m in mosse {
        let dopo = pos.clone().play(m).unwrap();
        // Gli accumulatori del figlio: una copia aggiornata con la mossa.
        let figlio = accumulatori_dopo(rete, acc, pos.turn(), &m);
        storia.push(chiave(&dopo));
        // negamax: si inverte il segno e la finestra
        let valore = -cerca(
            &dopo,
            profondita - 1,
            -beta,
            -alfa,
            storia,
            s_nodes,
            q_nodes,
            orologio,
            killer,
            false,
            rete,
            figlio.as_ref(),
        );
        storia.pop();
        if orologio.fermo {
            return 0;
        }
        // Taglio beta: l'avversario non permetterebbe mai questa posizione,
        // le mosse che restano non si guardano. Se la mossa era tranquilla
        // (né presa né promozione), diventa la killer di questa profondità.
        if valore >= beta {
            if !m.is_capture() && !m.is_promotion() {
                killer[profondita as usize] = Some(m);
            }
            return beta;
        }
        if valore > alfa {
            alfa = valore;
        }
    }
    alfa
}
