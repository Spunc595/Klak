use shakmaty::{Chess, Color, Move, Position, Role, Square};
use std::fs;

// Tutti i numeri della rete.
pub struct Rete {
    pub w1: Vec<i32>,
    pub b1: Vec<i32>,
    pub w2: Vec<i32>,
    pub b2: i32,
}

// Legge un numero a 16 bit che parte dal byte "inizio".
fn leggi_i16(byte: &Vec<u8>, inizio: usize) -> i32 {
    i16::from_le_bytes([byte[inizio], byte[inizio + 1]]) as i32
}

// Legge rete.bin e riempie la struttura. Se il file manca o è sbagliato, dà None.
// CAMBIA: la riga qui sotto, ora con "pub" e "-> Option<Rete>".
pub fn leggi_rete(percorso: &str) -> Option<Rete> {
    // CAMBIA: al posto di "let byte = fs::read(...).expect(...);" ora c'è questo match.
    let byte = match fs::read(percorso) {
        Ok(b) => b,
        Err(_) => return None,
    };
    // CAMBIA: nuovo controllo, da aggiungere.
    if byte.len() != (98568) {
        return None;
    }
    // Da qui in poi è tutto come prima, non toccare.
    let inizio_w1 = 4;
    let inizio_b1 = inizio_w1 + 768 * 64 * 2;
    let inizio_w2 = inizio_b1 + 64 * 2;
    let inizio_b2 = inizio_w2 + 64 * 2;
    let mut w1: Vec<i32> = Vec::new();
    for i in 0..(768 * 64) {
        w1.push(leggi_i16(&byte, inizio_w1 + i * 2));
    }
    let mut b1: Vec<i32> = Vec::new();
    let mut w2: Vec<i32> = Vec::new();
    for i in 0..64 {
        b1.push(leggi_i16(&byte, inizio_b1 + i * 2));
        w2.push(leggi_i16(&byte, inizio_w2 + i * 2));
    }
    let b2 = i32::from_le_bytes([
        byte[inizio_b2],
        byte[inizio_b2 + 1],
        byte[inizio_b2 + 2],
        byte[inizio_b2 + 3],
    ]);
    // CAMBIA: l'ultima riga prima era "Rete { w1, b1, w2, b2 }".
    Some(Rete { w1, b1, w2, b2 })
}

// Indice di un ingresso, con la casa data come numero da 0 a 63.
fn indice_da_casa(colore: Color, ruolo: Role, casa: usize, prospettiva: Color) -> usize {
    let mut casa = casa;
    let mut bianco = colore == Color::White;
    // Dalla prospettiva del nero, si scambia il colore e si ribalta la casa.
    if prospettiva == Color::Black {
        bianco = !bianco;
        casa = casa ^ 56;
    }
    let mut tipo = ruolo as usize - 1;
    if !bianco {
        tipo += 6;
    }
    tipo * 64 + casa
}

// Come prima, ma con una casa di shakmaty.
fn indice_ingresso(colore: Color, ruolo: Role, casa: Square, prospettiva: Color) -> usize {
    indice_da_casa(colore, ruolo, casa as usize, prospettiva)
}

// Calcola gli ingressi accesi visti dalla prospettiva di un colore.
fn indici_da_posizione(pos: &Chess, prospettiva: Color) -> Vec<usize> {
    // Dalla prospettiva del nero, la scacchiera si vede ribaltata.
    let mut indici: Vec<usize> = Vec::new();
    for (casa, pezzo) in pos.board().iter() {
        indici.push(indice_ingresso(pezzo.color, pezzo.role, casa, prospettiva));
    }
    indici
}

// Accumulatore: i 64 numeri dello strato nascosto, prima della ReLU.
fn accumulatore(rete: &Rete, indici: &Vec<usize>) -> Vec<i32> {
    let mut acc: Vec<i32> = Vec::new();
    for j in 0..64 {
        let mut somma = rete.b1[j];
        for indice in indici {
            somma += rete.w1[indice * 64 + j];
        }
        acc.push(somma);
    }
    acc
}

// Uscita della rete a partire dall'accumulatore.
fn uscita_da_accumulatore(rete: &Rete, acc: &Vec<i32>) -> i32 {
    let mut uscita = rete.b2;
    for j in 0..64 {
        // ReLU: i numeri negativi diventano 0.
        let nascosto = if acc[j] < 0 { 0 } else { acc[j] };
        uscita += nascosto * rete.w2[j];
    }
    uscita
}

// Somma all'accumulatore la riga di W1 di un ingresso.
fn aggiungi(rete: &Rete, acc: &mut Vec<i32>, indice: usize) {
    for j in 0..64 {
        acc[j] += rete.w1[indice * 64 + j];
    }
}

// Toglie dall'accumulatore la riga di W1 di un ingresso.
fn togli(rete: &Rete, acc: &mut Vec<i32>, indice: usize) {
    for j in 0..64 {
        acc[j] -= rete.w1[indice * 64 + j];
    }
}

// Aggiorna i due accumulatori per una mossa normale. "chi" è il colore che muove.
fn applica_normale(
    rete: &Rete,
    acc_b: &mut Vec<i32>,
    acc_n: &mut Vec<i32>,
    chi: Color,
    mossa: &Move,
) {
    if let Move::Normal {
        role,
        from,
        capture,
        to,
        promotion,
    } = *mossa
    {
        let avversario = if chi == Color::White {
            Color::Black
        } else {
            Color::White
        };
        // Il pezzo che parte.
        togli(rete, acc_b, indice_ingresso(chi, role, from, Color::White));
        togli(rete, acc_n, indice_ingresso(chi, role, from, Color::Black));
        // Il pezzo catturato, se c'è.
        if let Some(preso) = capture {
            togli(
                rete,
                acc_b,
                indice_ingresso(avversario, preso, to, Color::White),
            );
            togli(
                rete,
                acc_n,
                indice_ingresso(avversario, preso, to, Color::Black),
            );
        }
        // Il pezzo che arriva: con la promozione cambia ruolo.
        let nuovo = promotion.unwrap_or(role);
        aggiungi(rete, acc_b, indice_ingresso(chi, nuovo, to, Color::White));
        aggiungi(rete, acc_n, indice_ingresso(chi, nuovo, to, Color::Black));
    }
}

// Aggiorna i due accumulatori per una presa al varco.
fn applica_al_varco(
    rete: &Rete,
    acc_b: &mut Vec<i32>,
    acc_n: &mut Vec<i32>,
    chi: Color,
    mossa: &Move,
) {
    if let Move::EnPassant { from, to } = *mossa {
        let avversario = if chi == Color::White {
            Color::Black
        } else {
            Color::White
        };
        // Il pedone preso: riga di partenza, colonna di arrivo.
        let preso = (from as usize / 8) * 8 + (to as usize % 8);
        // Il pedone che parte.
        togli(
            rete,
            acc_b,
            indice_ingresso(chi, Role::Pawn, from, Color::White),
        );
        togli(
            rete,
            acc_n,
            indice_ingresso(chi, Role::Pawn, from, Color::Black),
        );
        // Il pedone preso.
        togli(
            rete,
            acc_b,
            indice_da_casa(avversario, Role::Pawn, preso, Color::White),
        );
        togli(
            rete,
            acc_n,
            indice_da_casa(avversario, Role::Pawn, preso, Color::Black),
        );
        // Il pedone che arriva.
        aggiungi(
            rete,
            acc_b,
            indice_ingresso(chi, Role::Pawn, to, Color::White),
        );
        aggiungi(
            rete,
            acc_n,
            indice_ingresso(chi, Role::Pawn, to, Color::Black),
        );
    }
}

// Aggiorna i due accumulatori per un arrocco.
fn applica_arrocco(
    rete: &Rete,
    acc_b: &mut Vec<i32>,
    acc_n: &mut Vec<i32>,
    chi: Color,
    mossa: &Move,
) {
    if let Move::Castle { king, rook } = *mossa {
        let re_da = king as usize;
        let torre_da = rook as usize;
        // Prima casa della riga del re: 0 per il bianco, 56 per il nero.
        let base = (re_da / 8) * 8;
        // Arrocco corto: la torre sta a destra del re.
        let corto = torre_da > re_da;
        let re_a = if corto { base + 6 } else { base + 2 };
        let torre_a = if corto { base + 5 } else { base + 3 };
        // Per il re e per la torre: si toglie dalla casa di partenza e si aggiunge su quella di arrivo.
        for (ruolo, da, a) in [(Role::King, re_da, re_a), (Role::Rook, torre_da, torre_a)] {
            togli(rete, acc_b, indice_da_casa(chi, ruolo, da, Color::White));
            togli(rete, acc_n, indice_da_casa(chi, ruolo, da, Color::Black));
            aggiungi(rete, acc_b, indice_da_casa(chi, ruolo, a, Color::White));
            aggiungi(rete, acc_n, indice_da_casa(chi, ruolo, a, Color::Black));
        }
    }
}

// Aggiorna i due accumulatori per una mossa qualunque. "chi" è il colore che muove.
fn applica_mossa(
    rete: &Rete,
    acc_b: &mut Vec<i32>,
    acc_n: &mut Vec<i32>,
    chi: Color,
    mossa: &Move,
) {
    match mossa {
        Move::Normal { .. } => applica_normale(rete, acc_b, acc_n, chi, mossa),
        Move::EnPassant { .. } => applica_al_varco(rete, acc_b, acc_n, chi, mossa),
        Move::Castle { .. } => applica_arrocco(rete, acc_b, acc_n, chi, mossa),
        // Le mosse "Put" esistono solo in una variante di scacchi: non servono.
        Move::Put { .. } => {}
    }
}

// Quanti punti vale un pedone in Klak, e la scala della rete (S al quadrato).
const PEDONE_KLAK: i64 = 99;
const SCALA: i64 = 1024 * 1024;

// Valutazione con la rete, nello stesso formato di "valuta": bianco meno nero.
pub fn valuta_nnue(rete: &Rete, pos: &Chess) -> i32 {
    let chi = pos.turn();
    let indici = indici_da_posizione(pos, chi);
    let acc = accumulatore(rete, &indici);
    let uscita = uscita_da_accumulatore(rete, &acc);
    // Si moltiplica in i64 per non uscire dai limiti, poi si divide per la scala.
    let punti = (uscita as i64 * PEDONE_KLAK / SCALA) as i32;
    // La rete dà il punteggio di chi muove: qui serve bianco meno nero.
    if chi == Color::White { punti } else { -punti }
}

// I due accumulatori di una posizione: uno visto dal bianco e uno visto dal nero.
#[derive(Clone)]
pub struct Accumulatori {
    pub b: Vec<i32>,
    pub n: Vec<i32>,
}

// Calcola da zero i due accumulatori di una posizione.
pub fn crea_accumulatori(rete: &Rete, pos: &Chess) -> Accumulatori {
    Accumulatori {
        b: accumulatore(rete, &indici_da_posizione(pos, Color::White)),
        n: accumulatore(rete, &indici_da_posizione(pos, Color::Black)),
    }
}

// Gli accumulatori dopo una mossa, a partire da quelli di prima. "chi" è chi muove.
// Senza rete o senza accumulatori dà None: la ricerca classica non ne ha bisogno.
pub fn accumulatori_dopo(
    rete: Option<&Rete>,
    acc: Option<&Accumulatori>,
    chi: Color,
    mossa: &Move,
) -> Option<Accumulatori> {
    if let (Some(r), Some(a)) = (rete, acc) {
        let mut nuovi = a.clone();
        applica_mossa(r, &mut nuovi.b, &mut nuovi.n, chi, mossa);
        return Some(nuovi);
    }
    None
}

// Valutazione dagli accumulatori: bianco meno nero, in punti di Klak.
pub fn valuta_da_accumulatori(rete: &Rete, acc: &Accumulatori, chi: Color) -> i32 {
    // Si usa l'accumulatore di chi muove.
    let giusto = if chi == Color::White { &acc.b } else { &acc.n };
    let uscita = uscita_da_accumulatore(rete, giusto);
    let punti = (uscita as i64 * PEDONE_KLAK / SCALA) as i32;
    if chi == Color::White { punti } else { -punti }
}
