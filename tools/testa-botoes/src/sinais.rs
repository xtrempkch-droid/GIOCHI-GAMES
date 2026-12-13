//! Fecho limpo quando o app é fechado por sinal.
//!
//! No aparelho o app não é fechado com um clique: o launcher manda `SIGTERM`,
//! o console pode mandar `SIGINT`, e uma sessão SSH que morre manda `SIGHUP`.
//! Sem isto, sair do app a meio deixa um ficheiro que acaba numa pressão
//! qualquer, e não se distingue "o utilizador desistiu no passo 4" de "faltou
//! premir os últimos seis".

use std::sync::atomic::{AtomicBool, Ordering};

static INTERROMPIDO: AtomicBool = AtomicBool::new(false);

extern "C" fn ao_receber_sinal(_: libc::c_int) {
    INTERROMPIDO.store(true, Ordering::SeqCst);
}

/// Instala os tratadores de `SIGTERM`, `SIGINT` e `SIGHUP`.
///
/// Tem de ser chamada **depois** de o SDL arrancar: o SDL instala os seus
/// próprios tratadores para transformar `SIGINT`/`SIGTERM` num evento de saída,
/// e sobrescrevê-los antes de ele arrancar desfazia essa ligação.
pub fn instalar() {
    let tratador = ao_receber_sinal as extern "C" fn(libc::c_int) as libc::sighandler_t;
    for sinal in [libc::SIGHUP, libc::SIGINT, libc::SIGTERM] {
        // SAFETY: `signal` com um ponteiro de função válido é a API C de sempre;
        // o tratador só escreve num `AtomicBool` (async-signal-safe).
        unsafe {
            libc::signal(sinal, tratador);
        }
    }
}

/// `true` quando um dos sinais já chegou.
pub fn interrompido() -> bool {
    INTERROMPIDO.load(Ordering::SeqCst)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_estado_comeca_limpo() {
        assert!(!interrompido());
    }

    #[test]
    fn instalar_nao_quebra_o_processo() {
        instalar();
        assert!(!interrompido());
    }
}
