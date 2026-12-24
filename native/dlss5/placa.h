// O quadro de avisos entre o Matrix e o jogo (ver `src/dlss5.rs`, que tem a mesma conta em Rust).
// Memória compartilhada `Local\MatrixDlss5-<pid do jogo>`; quem cria é a DLL, dentro do jogo.
#pragma once
#include <cstdint>

constexpr uint32_t PLACA_MAGIA = 0x354C444D; // "MDL5"
constexpr uint32_t PLACA_VERSAO = 1;
constexpr int NIVEIS = 9;
constexpr uint32_t PEDE_UPLIFT = 0x10000;

struct Nivel {
    volatile uint32_t tipo;    // 0 = nunca visto, 1 = float, 2 = int, 3 = unsigned
    volatile float visto;      // o que o mod mandou por último
    volatile float base;       // o valor do mod que o pedido substitui (NaN: o primeiro que vier)
    volatile float pedido;     // o que vai no lugar dele
    volatile uint32_t ligado;  // 1 = há pedido
};

struct Placa {
    volatile uint32_t magia, versao;
    volatile uint32_t armar;       // o Matrix pede: 1
    volatile uint32_t estado;      // 0 dormindo, 1 pronta, 2 sem a DLL da NVIDIA no jogo, 3 falhou
    volatile uint64_t quadros;     // quantas vezes o DLSS 5 rodou desde que ela acordou
    volatile uint64_t ultimo;      // GetTickCount64 da última vez
    volatile uint32_t tecla;       // a tecla virtual que liga e desliga o DLSS 5 no mod; no Uplift, PEDE_UPLIFT + 0 ou 1
    volatile uint32_t tecla_seq;   // o Matrix soma 1 para pedir um toque
    volatile uint32_t tecla_feita; // a DLL iguala quando o mod leu o toque
    volatile uint32_t mod_ligado;  // o Uplift: 0 não se sabe, 1 desligado, 2 ligado
    Nivel niveis[NIVEIS];
};
static_assert(sizeof(Nivel) == 20 && sizeof(Placa) == 48 + 20 * NIVEIS + 4, "a conta de src/dlss5.rs muda junto");
