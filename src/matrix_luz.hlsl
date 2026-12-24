/* A LUZ DO MATRIX (ver `matrix.rs`). Tudo aqui é uma grade de células: o fundo, o foco, o
 * jeito de a arte sumir no preto e a saída da intro. Nada anda em repouso. */
float mx_sorteio(float2 c) { return frac(sin(dot(c, float2(12.9898, 78.233))) * 43758.5453); }

// O fundo (BACKDROP, `params.w` em 5): preto esverdeado, com a luz que vem do alto à direita e
// um campo de pontos que cresce onde ela bate. fill = o preto do tema; border.a = a força.
float4 mx_fundo(VSOut i) {
    float2 px = i.t * viewport;
    float larg = viewport.x / viewport.y;
    float2 p = px / viewport.y;
    float2 a = (p - float2(larg * 0.90, 0.06)) / float2(1.15, 0.80);
    float2 b = (p - float2(larg * 0.42, 1.16)) / float2(1.10, 0.42);
    float luz = exp(-dot(a, a) * 1.5), chao = exp(-dot(b, b) * 1.5);
    float3 cor = i.fill.rgb + float3(0.010, 0.062, 0.038) * luz + float3(0.004, 0.030, 0.019) * chao;
    float passo = max(round(viewport.y / 1080.0 * 22.0), 8.0);
    float2 cel = floor(px / passo);
    float2 q = (frac(px / passo) - 0.5) * passo;
    float2 c = (cel + 0.5) * passo / viewport.y;
    float2 ca = (c - float2(larg * 0.94, 0.16)) / float2(0.95, 0.80);
    float2 cb = (c - float2(larg * 0.52, 1.10)) / float2(0.95, 0.30);
    float onda = 0.5 + 0.5 * sin(c.x * 3.4 + sin(c.y * 2.7 + 0.5) * 1.5 - c.y * 2.1);
    float forca = saturate((exp(-dot(ca, ca) * 1.8) + 0.55 * exp(-dot(cb, cb) * 1.8)) * (0.18 + 0.82 * onda * onda));
    float r = passo * (0.045 + 0.20 * forca);
    float ponto = saturate(0.5 - sd_round_box(q, r.xx, r * 0.5));
    cor += float3(0.070, 0.560, 0.310) * ponto * (0.05 + 0.42 * forca) * i.border.a * smoothstep(0.0, 0.10, forca);
    cor += (mx_sorteio(floor(px)) - 0.5) / 255.0;
    return float4(max(cor, 0.0) * i.fill.a, i.fill.a);
}

// A luz que o foco joga em volta (GLOW, `params.w` em 1): só do lado de fora da peça.
// params.x = o canto dela, params.y = até onde a luz chega.
float4 mx_halo(VSOut i) {
    float alcance = max(i.params.y, 1.0);
    float2 dentro = max(i.half_size - alcance, 1.0);
    float d = sd_round_box(i.local, dentro, min(i.params.x, min(dentro.x, dentro.y)));
    float k = saturate(1.0 - max(d, 0.0) / alcance);
    float a = k * k * (0.35 + 0.65 * k) * saturate(d + 1.5) * i.fill.a;
    return float4(i.fill.rgb * a, a);
}

/* As peças (SOLID). `params.w`: 7 a chapa em repouso, 8 a chapa acesa do foco, 9 a arte que se
 * desfaz em células, 10 uma célula da marca, 11 a tela que se abre em células, 12 o fio de
 * células que marca o que está escolhido, 13 o campo de pontos da intro com a onda. */
float4 mx_peca(VSOut i) {
    float tipo = i.params.w;
    if (tipo > 12.5) {
        // border.xy = o meio da onda, uv.x = até onde ela chegou (alturas de tela), uv.y = quanto
        // do campo já surgiu.
        float2 px = i.t * viewport;
        float passo = max(i.params.x, 4.0);
        float2 cel = floor(px / passo);
        float2 q = (frac(px / passo) - 0.5) * passo;
        float r = length((cel + 0.5) * passo - i.border.xy) / viewport.y;
        float s = mx_sorteio(cel);
        // Em volta da marca o campo fica apagado: os pontos nos vãos dela viravam uma cerca.
        float fora = smoothstep(0.15, 0.24, r);
        float base = fora * saturate(i.uv.y * 1.7 - r * 0.8 - s * 0.35) * exp(-r * 2.6) * (0.45 + 0.55 * s);
        float na = (r - i.uv.x) / 0.085;
        float frente = i.uv.x > 0.001 ? fora * exp(-na * na) * exp(-i.uv.x * 1.5) * (0.6 + 0.4 * s) : 0.0;
        float f = saturate(base * 0.42 + frente);
        float lado = passo * (0.07 + 0.27 * f);
        float a = saturate(0.5 - sd_round_box(q, lado.xx, lado * 0.45)) * f * i.fill.a;
        return float4(lerp(i.fill.rgb, float3(0.80, 1.0, 0.90), frente * 0.4) * a, a);
    }
    if (tipo > 11.5) {
        // Células do tamanho da altura, que apagam para a direita: a luz correndo.
        float lado = max(i.half_size.y * 2.0, 2.0);
        float passo = lado * 1.62;
        float x = i.local.x + i.half_size.x;
        float n = floor(x / passo);
        float cabe = step((n + 1.0) * passo - (passo - lado), i.half_size.x * 2.0 + 0.5);
        float2 q = float2(x - (n + 0.5) * passo + (passo - lado) * 0.5, i.local.y);
        float a = saturate(0.5 - sd_round_box(q, (lado * 0.5).xx, lado * 0.22)) * cabe;
        a *= lerp(1.0, 0.30, smoothstep(0.10, 1.0, i.t.x)) * i.fill.a;
        return float4(i.fill.rgb * a, a);
    }
    if (tipo > 10.5) {
        // uv.x = quanto já abriu, params.x = o lado da célula, uv.y = o meio da onda (altura).
        float2 px = i.t * i.half_size * 2.0;
        float lado = max(i.params.x, 4.0);
        float2 cel = floor(px / lado);
        float2 q = (frac(px / lado) - 0.5) * lado;
        float2 c = ((cel + 0.5) * lado - i.half_size * float2(1.0, 2.0 * i.uv.y)) / i.half_size.x;
        float quando = saturate(length(c) / 1.16) * 0.62 + mx_sorteio(cel) * 0.14;
        float abre = saturate((i.uv.x - quando) / 0.24);
        abre = abre * abre * (3.0 - 2.0 * abre);
        float r = lado * 0.5 * (1.0 - abre) + (abre < 0.001 ? 1.0 : 0.0);
        float a = saturate(0.5 - sd_round_box(q, r.xx, r * 0.35 * saturate(abre * 6.0)));
        // Só uma parte das células acende: todas juntas viravam uma parede verde.
        float brasa = saturate(abre * 5.0) * (1.0 - abre) * step(0.58, mx_sorteio(cel + 11.0)) * (0.35 + 0.65 * mx_sorteio(cel + 5.0));
        return float4((i.fill.rgb + i.border.rgb * brasa * i.border.a) * a * i.fill.a, a * i.fill.a);
    }
    if (tipo > 8.5 && tipo < 9.5) {
        // Do nada (`uv.x`) ao cheio (`uv.y`), pelo alto ou pelo lado conforme `params.y`.
        float lado = max(i.params.x, 4.0);
        float2 px = i.local + i.half_size;
        float2 cel = floor(px / lado);
        float2 c = (cel + 0.5) * lado / (i.half_size * 2.0);
        float t = i.params.y > 0.5 ? 1.0 - i.t.x : i.t.y;
        float tc = i.params.y > 0.5 ? 1.0 - c.x : c.y;
        float s = mx_sorteio(cel);
        float liso = smoothstep(0.0, 1.0, t);
        float bloco = smoothstep(0.0, 1.0, saturate(tc + (s - 0.5) * 0.34));
        float a = lerp(liso, bloco, 0.20 * saturate(t * 4.0) * saturate((1.0 - t) * 3.0)) * i.fill.a;
        return float4(i.fill.rgb * a, a);
    }
    float raio = min(i.params.x, min(i.half_size.x, i.half_size.y));
    float d = sd_round_box(i.local, i.half_size, raio);
    float aa = saturate(0.5 - d);
    if (aa <= 0.0) { return float4(0, 0, 0, 0); }
    if (tipo > 9.5) {
        float3 cor = lerp(i.fill.rgb, i.border.rgb, i.t.y);
        float beira = saturate(1.0 + d / max(i.half_size.y * 0.22, 1.0));
        cor += 0.16 * beira * (1.0 - i.t.y) * i.fill.a;
        float a = i.fill.a * aa;
        return float4(saturate(cor) * a, a);
    }
    float s = max(i.uv.x, 0.4);
    float alto = 1.0 - i.t.y;
    float4 col = i.fill;
    if (tipo > 7.5) {
        // Acesa: a luz vem de cima, e a ponta direita se desfaz em células mais claras.
        float vivo = i.uv.y;
        col.rgb *= 1.0 + vivo * (0.10 * alto - 0.13 * i.t.y);
        col.rgb = lerp(col.rgb, float3(0.86, 1.0, 0.92), vivo * 0.20 * alto * alto);
        float lado = 9.0 * s;
        float2 px = i.local - float2(i.half_size.x, -i.half_size.y);
        float2 cel = floor(px / lado);
        float2 q = (frac(px / lado) - 0.5) * lado;
        float alcance = min(i.half_size.x * 0.9, 190.0 * s);
        float perto = saturate(1.0 + (cel.x + 0.5) * lado / alcance);
        float acesa = step(0.62, mx_sorteio(cel + 3.0)) * perto * perto;
        float bloco = saturate(0.5 - sd_round_box(q, (lado * 0.38).xx, lado * 0.10));
        col.rgb = lerp(col.rgb, float3(0.82, 1.0, 0.90), vivo * 0.26 * bloco * acesa);
        float fio = saturate(1.0 + d / (1.4 * s)) * alto;
        col.rgb = lerp(col.rgb, float3(0.90, 1.0, 0.95), vivo * 0.55 * fio);
    } else {
        // Em repouso: um nada mais clara no alto, com o fio de luz na beira.
        col.rgb *= 1.0 + 0.22 * alto - 0.10 * i.t.y;
        float fio = saturate(1.0 + d / (1.3 * s));
        col.rgb += float3(0.34, 0.62, 0.48) * fio * (0.045 + 0.17 * alto * alto);
        col.a = max(col.a, fio * 0.20 * alto * col.a);
    }
    float traco = i.params.y;
    if (traco > 0.0) {
        float beira = saturate(0.5 + d + traco);
        col.rgb = lerp(col.rgb, i.border.rgb, beira * i.border.a);
        col.a = max(col.a, i.border.a * beira);
    }
    float a = col.a * aa;
    float3 cor = col.rgb * a + (mx_sorteio(floor(i.local)) - 0.5) / 255.0 * aa;
    return float4(max(cor, 0.0), a);
}
