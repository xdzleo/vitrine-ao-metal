"""Laboratório de movimento da Vitrine — testar o movimento SEM compilar.

A mesma ideia das ferramentas de design de sistema: o movimento é especificado por
números, medido contra um contrato e visto num protótipo, antes de ir para o app.

    python scripts/motion_lab.py            # mede, confere o contrato, gera o protótipo
    python scripts/motion_lab.py --quiet    # só o veredito (código de saída 1 se falhar)

O QUE ELE FAZ:
  1. Lê as constantes direto de `src/motion.rs` (FOCUS_RATE, GRID_SPRING, TAB_SLIDE...).
     Mudou um número lá, rodou isto: nada de cargo.
  2. Roda as MESMAS equações do app — `Mola::step`, `Follow::step`, `spring_ease`,
     `stretch` — quadro a quadro, a 60, 120 e 144 Hz.
  3. Confere o contrato (abaixo) e imprime as medidas.
  4. Gera `artifacts/motion-lab/index.html`: curvas, comparação com a curva antiga e um
     protótipo interativo (menu com lente líquida, grade com anel e rolagem, troca de aba
     deslizando, ficha nascendo da capa) rodando com esses números.

O CONTRATO (o que "fluido" quer dizer aqui, em números):
  - sem quique: nunca passa do alvo mais que 0,5% do caminho;
  - sem tranco: nenhum quadro de 60 Hz anda mais que 20% de uma casa (a curva antiga
    andava 28% no primeiro quadro: é o "tranco" que o olho lia como salto);
  - meio caminho entre 60 e 140 ms; visualmente pousado (98%) antes de 420 ms;
  - embalo guardado: com o direcional seguro (um alvo novo a cada 90 ms), a velocidade
    nunca cai a zero entre casas;
  - repouso exato: o valor termina IGUAL ao alvo e o canal para de pedir quadro;
  - as transições de lugar (deslize de aba, entrada da ficha) são monótonas e terminam
    em 1 exatamente na duração.
"""
from __future__ import annotations

import argparse
import json
import math
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MOTION = ROOT / "src" / "motion.rs"
OUT = ROOT / "artifacts" / "motion-lab"


# ---------------------------------------------------------------- constantes do app

def read_constants() -> dict:
    src = MOTION.read_text(encoding="utf-8")
    consts = {}
    for name, value in re.findall(r"pub const ([A-Z_]+): f32 = ([0-9.]+);", src):
        consts[name] = float(value)
    m = re.search(r"pub const MAX_DT: f32 = 1\.0 / ([0-9.]+);", src)
    consts["MAX_DT"] = 1.0 / float(m.group(1)) if m else 1.0 / 60.0
    m = re.search(r"\(1\.0 \+ ([0-9.]+) \* k, 1\.0 - ([0-9.]+) \* k\)", src)
    consts["STRETCH_W"], consts["STRETCH_H"] = (float(m.group(1)), float(m.group(2))) if m else (0.0, 0.0)
    m = re.search(r"let w = ([0-9.]+) \* x;", src)
    consts["SPRING_EASE_K"] = float(m.group(1)) if m else 7.0
    need = ["FOCUS_RATE", "EMPHASIS_RATE", "SCROLL_RATE", "GRID_SPRING", "TAB_SLIDE", "SCREEN_IN", "HERO_SWAP", "HERO_OUT"]
    missing = [n for n in need if n not in consts]
    if missing:
        sys.exit(f"motion.rs sem as constantes: {missing}")
    return consts


# ---------------------------------------------------------------- as equações do app

class Mola:
    """`motion::Mola` — mola criticamente amortecida, solução exata por quadro."""

    def __init__(self, value=0.0):
        self.value, self.velocity, self.live = value, 0.0, True

    def step(self, target, rate, dt, eps):
        x = self.value - target
        e = math.exp(-rate * dt)
        t = (self.velocity + rate * x) * dt
        self.value = target + (x + t) * e
        self.velocity = (self.velocity - rate * t) * e
        if abs(target - self.value) <= eps and abs(self.velocity) <= eps * rate:
            self.value, self.velocity = target, 0.0
            return False
        return True


class Follow:
    """`motion::Follow` — aproximação exponencial (a curva antiga do foco)."""

    def __init__(self, value=0.0):
        self.value = value

    def step(self, target, rate, dt, eps):
        self.value += (target - self.value) * (1.0 - math.exp(-rate * dt))
        if abs(target - self.value) <= eps:
            self.value = target
            return False
        return True


def spring_ease(x, k):
    if x >= 1.0:
        return 1.0
    if x <= 0.0:
        return 0.0
    w = k * x
    end = 1.0 - (1.0 + k) * math.exp(-k)
    return (1.0 - (1.0 + w) * math.exp(-w)) / end


def stretch(gap, cw, ch):
    d = min(abs(gap), 1.0)
    k = d * (2.0 - d)
    return 1.0 + cw * k, 1.0 - ch * k


# ---------------------------------------------------------------- medidas

def run(channel, target, rate, hz, max_dt, eps=0.002, seconds=1.5, retarget=None):
    """Simula um canal. `retarget`: lista de (tempo, novo alvo). Devolve amostras."""
    dt = min(1.0 / hz, max_dt)
    samples = [(0.0, channel.value, 0.0)]
    t, moving, events = 0.0, True, list(retarget or [])
    while t < seconds and (moving or events):
        t += 1.0 / hz
        while events and events[0][0] <= t:
            target = events.pop(0)[1]
            moving = True
        moving = channel.step(target, rate, dt, eps)
        samples.append((t, channel.value, getattr(channel, "velocity", 0.0)))
    return samples, target


def metrics(samples, start, target):
    dist = target - start
    norm = [(t, (v - start) / dist) for t, v, _ in samples]
    first = norm[1][1] if len(norm) > 1 else 1.0
    steps = [b[1] - a[1] for a, b in zip(norm, norm[1:])]
    t_at = lambda p: next((t for t, v in norm if v >= p), float("inf"))
    over = max(0.0, max(v for _, v in norm) - 1.0)
    settle = next((t for t, v in norm if v == 1.0), float("inf"))
    # solavanco: a maior mudança de passo entre quadros (aceleração por quadro)
    jerk = max((abs(b - a) for a, b in zip(steps, steps[1:])), default=0.0)
    return {
        "primeiro_quadro_pct": round(first * 100, 1),
        "maior_passo_pct": round(max(steps, default=0) * 100, 1),
        "meio_ms": round(t_at(0.5) * 1000),
        "pousado_98_ms": round(t_at(0.98) * 1000),
        "encaixe_exato_ms": round(settle * 1000) if settle != float("inf") else None,
        "quique_pct": round(over * 100, 2),
        "solavanco_pct": round(jerk * 100, 2),
    }


def hold_check(rate, hz, max_dt, casas=6, cada=0.09):
    """Direcional seguro: um alvo novo a cada `cada` s. A velocidade nunca zera."""
    ch = Mola(0.0)
    events = [(cada * i, float(i)) for i in range(1, casas + 1)]
    samples, _ = run(ch, 0.0, rate, hz, max_dt, retarget=events, seconds=cada * casas + 0.8)
    window = [s for s in samples if cada * 1.2 < s[0] < cada * casas]
    min_v = min(s[2] for s in window) if window else 0.0
    lag = max(i * 1.0 - next((v for t, v, _ in samples if t >= cada * (i + 1) - 1e-6), 0.0) for i in range(1, casas))
    return {"velocidade_minima_casas_por_s": round(min_v, 2), "atraso_maximo_casas": round(lag, 2)}, samples


# ---------------------------------------------------------------- contrato

def contract(c, report):
    fails = []

    def check(ok, msg):
        if not ok:
            fails.append(msg)

    for hz, m in report["foco_1_casa"].items():
        check(m["quique_pct"] <= 0.5, f"foco {hz} Hz: quique {m['quique_pct']}% (máx 0,5%)")
        if hz == "60":
            check(m["maior_passo_pct"] <= 20.0, f"foco 60 Hz: um quadro andou {m['maior_passo_pct']}% de uma casa (máx 20%: tranco)")
            check(60 <= m["meio_ms"] <= 140, f"foco 60 Hz: meio caminho em {m['meio_ms']} ms (60–140)")
            check(m["pousado_98_ms"] <= 420, f"foco 60 Hz: pousado em {m['pousado_98_ms']} ms (máx 420)")
        check(m["encaixe_exato_ms"] is not None, f"foco {hz} Hz: nunca encaixou exato no alvo")
    h = report["direcional_seguro"]
    check(h["velocidade_minima_casas_por_s"] > 0.5, f"direcional seguro: a velocidade caiu a {h['velocidade_minima_casas_por_s']} casas/s entre casas (recomeço a cada casa)")
    check(h["atraso_maximo_casas"] <= 1.5, f"direcional seguro: a lente ficou {h['atraso_maximo_casas']} casas atrás do foco (máx 1,5)")
    g = report["rolagem_grade_1_fileira"]["60"]
    check(g["quique_pct"] <= 0.5, f"rolagem da grade: quique {g['quique_pct']}%")
    check(g["pousado_98_ms"] <= 600, f"rolagem da grade: pousada em {g['pousado_98_ms']} ms (máx 600)")
    for name in ("deslize_de_aba", "entrada_da_ficha"):
        tr = report[name]
        check(tr["monotona"], f"{name}: a curva volta para trás")
        check(tr["termina_em_1"], f"{name}: não termina em 1 na duração")
    return fails


# ---------------------------------------------------------------- relatório

def build(c):
    max_dt = c["MAX_DT"]
    report = {"constantes": {k: c[k] for k in sorted(c)}}
    report["foco_1_casa"] = {}
    curves = {}
    for hz in (60, 120, 144):
        s, tgt = run(Mola(0.0), 1.0, c["FOCUS_RATE"], hz, max_dt)
        report["foco_1_casa"][str(hz)] = metrics(s, 0.0, tgt)
        if hz == 60:
            curves["mola"] = [(t, v) for t, v, _ in s]
    s, tgt = run(Follow(0.0), 1.0, 34.0, 60, max_dt)
    report["curva_antiga_exponencial_34"] = metrics(s, 0.0, tgt)
    curves["antiga"] = [(t, v) for t, v, _ in s]
    s, tgt = run(Mola(0.0), 4.0, c["FOCUS_RATE"], 60, max_dt)
    report["foco_4_casas"] = metrics(s, 0.0, tgt)
    report["direcional_seguro"], hold = hold_check(c["FOCUS_RATE"], 60, max_dt)
    curves["segurando"] = [(t, v) for t, v, _ in hold]
    report["rolagem_grade_1_fileira"] = {}
    for hz in (60, 144):
        s, tgt = run(Mola(0.0), 1.0, c["GRID_SPRING"], hz, max_dt)
        report["rolagem_grade_1_fileira"][str(hz)] = metrics(s, 0.0, tgt)
    k = c["SPRING_EASE_K"]
    for name, dur in (("deslize_de_aba", c["TAB_SLIDE"] - 0.10), ("entrada_da_ficha", c["SCREEN_IN"])):
        xs = [i / 200 for i in range(201)]
        ys = [spring_ease(x, k) for x in xs]
        report[name] = {
            "duracao_ms": round(dur * 1000),
            "monotona": all(b >= a for a, b in zip(ys, ys[1:])),
            "termina_em_1": abs(ys[-1] - 1.0) < 1e-9,
            "meio_ms": round(next(x for x, y in zip(xs, ys) if y >= 0.5) * dur * 1000),
        }
        curves[name] = [(x * dur, y) for x, y in zip(xs, ys)]
    report["lente_liquida_maximo"] = dict(zip(("largura", "altura"), (round(v, 3) for v in stretch(0.5, c["STRETCH_W"], c["STRETCH_H"]))))
    return report, curves


def html(c, report, curves, fails) -> str:
    data = json.dumps({"c": c, "report": report, "curves": curves, "fails": fails})
    return HTML.replace("__DATA__", data)


def main():
    # O console do Windows não é UTF-8 por padrão (e `-I` ignora PYTHONIOENCODING).
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--quiet", action="store_true")
    ap.add_argument("--set", action="append", default=[], metavar="NOME=VALOR",
                    help="experimentar um valor sem mexer no código, ex.: --set FOCUS_RATE=22")
    args = ap.parse_args()
    c = read_constants()
    for item in args.set:
        name, _, value = item.partition("=")
        c[name.strip()] = float(value)
        print(f"experimento: {name.strip()} = {value} (motion.rs não foi alterado)")
    report, curves = build(c)
    fails = contract(c, report)
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    (OUT / "index.html").write_text(html(c, report, curves, fails), encoding="utf-8")
    if not args.quiet:
        r = report
        print("LABORATÓRIO DE MOVIMENTO — constantes lidas de src/motion.rs")
        print(f"  FOCUS_RATE={c['FOCUS_RATE']}  GRID_SPRING={c['GRID_SPRING']}  TAB_SLIDE={c['TAB_SLIDE']}  SCREEN_IN={c['SCREEN_IN']}")
        print("\nfoco, uma casa (mola):")
        for hz, m in r["foco_1_casa"].items():
            print(f"  {hz:>3} Hz  1º quadro {m['primeiro_quadro_pct']:5}%  maior passo {m['maior_passo_pct']:5}%  meio {m['meio_ms']:4} ms  "
                  f"pousado {m['pousado_98_ms']:4} ms  encaixe {m['encaixe_exato_ms']} ms  quique {m['quique_pct']}%")
        a = r["curva_antiga_exponencial_34"]
        print(f"  antiga   1º quadro {a['primeiro_quadro_pct']:5}%  maior passo {a['maior_passo_pct']:5}%  meio {a['meio_ms']:4} ms  (o tranco)")
        print(f"\nfoco, quatro casas: meio {r['foco_4_casas']['meio_ms']} ms, pousado {r['foco_4_casas']['pousado_98_ms']} ms")
        h = r["direcional_seguro"]
        print(f"direcional seguro (90 ms/casa): velocidade mínima {h['velocidade_minima_casas_por_s']} casas/s, atraso máx {h['atraso_maximo_casas']} casas")
        g = r["rolagem_grade_1_fileira"]["60"]
        print(f"rolagem da grade, uma fileira: meio {g['meio_ms']} ms, pousada {g['pousado_98_ms']} ms, quique {g['quique_pct']}%")
        for n in ("deslize_de_aba", "entrada_da_ficha"):
            t = r[n]
            print(f"{n.replace('_', ' ')}: {t['duracao_ms']} ms, meio em {t['meio_ms']} ms, monótona={t['monotona']}")
        print(f"lente líquida no meio do caminho: largura ×{r['lente_liquida_maximo']['largura']}, altura ×{r['lente_liquida_maximo']['altura']}")
        print(f"\nprotótipo: {OUT / 'index.html'}")
    if fails:
        print("\nCONTRATO QUEBRADO:")
        for f in fails:
            print("  ✗ " + f)
        sys.exit(1)
    print("\ncontrato de movimento: OK")


HTML = r"""<!doctype html><html lang="pt-BR"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>Laboratório de movimento</title>
<style>
:root{--ink:#07090f;--glass:rgba(255,255,255,.07);--line:rgba(255,255,255,.14);--tx:#f4f7fb;--mut:#a5b0c2;--ac:#2ee6a8}
*{box-sizing:border-box;margin:0}body{background:var(--ink);color:var(--tx);font:15px/1.45 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;padding:28px}
h1{font-size:26px;font-weight:700}h2{font-size:17px;margin:26px 0 10px;color:var(--mut);font-weight:600;letter-spacing:.04em;text-transform:uppercase}
.ok{color:var(--ac)}.bad{color:#ff8a80}.row{display:flex;gap:18px;flex-wrap:wrap}.card{background:var(--glass);border:1px solid var(--line);border-radius:18px;padding:16px}
table{border-collapse:collapse;font-variant-numeric:tabular-nums}td,th{padding:4px 12px 4px 0;text-align:left}th{color:var(--mut);font-weight:500}
svg{display:block}.stage{position:relative;width:960px;height:560px;border-radius:22px;overflow:hidden;background:radial-gradient(1200px 500px at 20% 10%,#12312a,#07090f)}
.bar{position:absolute;left:24px;top:22px;display:flex;gap:4px;padding:6px;border-radius:999px;background:var(--glass);border:1px solid var(--line)}
.tab{position:relative;z-index:1;padding:9px 20px;border-radius:999px;color:var(--mut);font-weight:600;transition:none}
.lens{position:absolute;z-index:0;border-radius:999px;background:#fff;box-shadow:0 0 30px rgba(255,255,255,.18)}
.grid{position:absolute;left:24px;top:110px;right:24px;bottom:20px;overflow:hidden}
.cover{position:absolute;width:118px;height:177px;border-radius:12px;border:1px solid rgba(255,255,255,.12)}
.ring{position:absolute;border:3px solid #fff;border-radius:18px;box-shadow:0 0 24px rgba(46,230,168,.45)}
.detail{position:absolute;inset:0;background:linear-gradient(90deg,#07090f 30%,rgba(7,9,15,.2)),linear-gradient(135deg,#1d5c4b,#0b1220);display:none;padding:60px}
.detail h3{font-size:46px}.hint{color:var(--mut);margin-top:10px}kbd{background:var(--glass);border:1px solid var(--line);border-radius:6px;padding:1px 7px}
</style></head><body>
<h1>Laboratório de movimento</h1><p class="hint">Constantes lidas de <code>src/motion.rs</code>; as mesmas equações do app (mola, exponencial, <code>spring_ease</code>, lente líquida). Nada aqui foi compilado.</p>
<div id="verdict"></div>
<h2>Curvas — uma casa a 60 Hz</h2><div class="row"><div class="card"><svg id="curve" width="560" height="260"></svg></div><div class="card"><table id="table"></table></div></div>
<h2>Direcional seguro — um alvo novo a cada 90 ms</h2><div class="card"><svg id="hold" width="900" height="200"></svg></div>
<h2>Protótipo</h2>
<p class="hint"><kbd>←</kbd><kbd>→</kbd><kbd>↑</kbd><kbd>↓</kbd> andar · <kbd>Q</kbd><kbd>E</kbd> trocar de aba (desliza) · <kbd>Enter</kbd> abrir a ficha (nasce da capa) · <kbd>Esc</kbd> voltar · <kbd>1</kbd> curva antiga / <kbd>2</kbd> mola</p>
<div class="stage" id="stage"><div class="bar" id="bar"><div class="lens" id="lens"></div></div><div class="grid" id="grid"></div>
<div class="detail" id="detail"><div style="color:var(--ac);letter-spacing:.2em;font-weight:700">● FICHA</div><h3 id="dtitle">Jogo</h3><p class="hint">A página cresce de 90% a 100% a partir da capa, com a curva de mola.</p></div></div>
<script>
const D=__DATA__;const C=D.c;
// ------- veredito e tabela
document.getElementById('verdict').innerHTML=D.fails.length?'<h2 class="bad">Contrato quebrado</h2><ul>'+D.fails.map(f=>'<li class="bad">'+f+'</li>').join('')+'</ul>':'<h2 class="ok">Contrato de movimento: OK</h2>';
const R=D.report,rows=[['','1º quadro','maior passo','meio','pousado','quique']];
for(const[hz,m]of Object.entries(R.foco_1_casa))rows.push(['mola '+hz+' Hz',m.primeiro_quadro_pct+'%',m.maior_passo_pct+'%',m.meio_ms+' ms',m.pousado_98_ms+' ms',m.quique_pct+'%']);
const a=R.curva_antiga_exponencial_34;rows.push(['antiga (exp 34)',a.primeiro_quadro_pct+'%',a.maior_passo_pct+'%',a.meio_ms+' ms',a.pousado_98_ms+' ms',a.quique_pct+'%']);
document.getElementById('table').innerHTML=rows.map((r,i)=>'<tr>'+r.map(c=>i?'<td>'+c+'</td>':'<th>'+c+'</th>').join('')+'</tr>').join('');
function plot(id,series,tmax,ymax){const s=document.getElementById(id),W=+s.getAttribute('width'),H=+s.getAttribute('height'),p=28;let g='<line x1="'+p+'" y1="'+(H-p)+'" x2="'+(W-6)+'" y2="'+(H-p)+'" stroke="#334"/>';
for(const[name,pts,col]of series){g+='<polyline fill="none" stroke="'+col+'" stroke-width="2.4" points="'+pts.map(([t,v])=>(p+t/tmax*(W-p-10)).toFixed(1)+','+(H-p-v/ymax*(H-2*p)).toFixed(1)).join(' ')+'"/>';}
let x=W-200;series.forEach(([n,,col],i)=>{g+='<text x="'+x+'" y="'+(20+i*18)+'" fill="'+col+'" font-size="13">'+n+'</text>'});s.innerHTML=g;}
plot('curve',[['mola (agora)',D.curves.mola,'#2ee6a8'],['exponencial antiga',D.curves.antiga,'#ff8a80'],['deslize de aba',D.curves.deslize_de_aba,'#8ab4ff']],0.6,1.05);
plot('hold',[['lente (mola)',D.curves.segurando,'#2ee6a8']],1.4,6.4);
// ------- molas do protótipo (as mesmas contas do app)
class Mola{constructor(v){this.v=v;this.vel=0}step(t,r,dt,e){const x=this.v-t,E=Math.exp(-r*dt),k=(this.vel+r*x)*dt;this.v=t+(x+k)*E;this.vel=(this.vel-r*k)*E;if(Math.abs(t-this.v)<=e&&Math.abs(this.vel)<=e*r){this.v=t;this.vel=0;return false}return true}}
class Follow{constructor(v){this.v=v;this.vel=0}step(t,r,dt,e){this.v+=(t-this.v)*(1-Math.exp(-r*dt));if(Math.abs(t-this.v)<=e){this.v=t;return false}return true}}
const easeK=C.SPRING_EASE_K,sEase=x=>x>=1?1:x<=0?0:(1-(1+easeK*x)*Math.exp(-easeK*x))/(1-(1+easeK)*Math.exp(-easeK));
const stretch=g=>{const d=Math.min(Math.abs(g),1),k=d*(2-d);return[1+C.STRETCH_W*k,1-C.STRETCH_H*k]};
let useOld=false;const tabsN=['Biblioteca','Steam','Xbox','Catálogo','Clássicos'];const bar=document.getElementById('bar'),lens=document.getElementById('lens');
const tabEls=tabsN.map(n=>{const e=document.createElement('div');e.className='tab';e.textContent=n;bar.appendChild(e);return e});
let tab=0,lensM=new Mola(0),sel=0,colM=new Mola(0),rowM=new Mola(0),scrollM=new Mola(0),slide={t:9,dir:0},detail={open:false,t:9,ox:0,oy:0};
const cols=7,cw=132,chh=196,grid=document.getElementById('grid');let covers=[];
function fill(){grid.innerHTML='';covers=[];for(let i=0;i<42;i++){const e=document.createElement('div');e.className='cover';const h=(i*47+tab*90)%360;e.style.background='linear-gradient(160deg,hsl('+h+' 55% 45%),hsl('+(h+40)+' 50% 18%))';grid.appendChild(e);covers.push(e)}
const r=document.createElement('div');r.className='ring';r.id='ring';grid.appendChild(r)}
fill();
addEventListener('keydown',ev=>{const k=ev.key;if(k==='1')useOld=true;if(k==='2')useOld=false;
if(detail.open){if(k==='Escape'){detail.open=false;document.getElementById('detail').style.display='none'}return}
if(k==='ArrowRight')sel=Math.min(41,sel+1);if(k==='ArrowLeft')sel=Math.max(0,sel-1);if(k==='ArrowDown')sel=Math.min(41,sel+cols);if(k==='ArrowUp')sel=Math.max(0,sel-cols);
if(k==='e'||k==='q'){const n=k==='e'?Math.min(4,tab+1):Math.max(0,tab-1);if(n!==tab){slide={t:0,dir:Math.sign(n-tab)};tab=n;fill()}}
if(k==='Enter'){const c=covers[sel].getBoundingClientRect(),st=document.getElementById('stage').getBoundingClientRect();detail={open:true,t:0,ox:c.left-st.left+c.width/2,oy:c.top-st.top+c.height/2};document.getElementById('dtitle').textContent='Jogo '+(sel+1);document.getElementById('detail').style.display='block'}
ev.preventDefault()});
let last=performance.now();
function frame(now){const dt=Math.min((now-last)/1000,C.MAX_DT);last=now;const rate=useOld?34:C.FOCUS_RATE;
if(useOld&&!(lensM instanceof Follow)){lensM=Object.assign(new Follow(lensM.v));colM=Object.assign(new Follow(colM.v));rowM=Object.assign(new Follow(rowM.v))}
if(!useOld&&(lensM instanceof Follow)){lensM=new Mola(lensM.v);colM=new Mola(colM.v);rowM=new Mola(rowM.v)}
lensM.step(tab,rate,dt,.002);colM.step(sel%cols,rate,dt,.002);rowM.step(Math.floor(sel/cols),rate,dt,.002);
const wantScroll=Math.max(0,Math.floor(sel/cols)-1)*chh;scrollM.step(wantScroll,C.GRID_SPRING,dt,.5);
// lente líquida
const i0=Math.floor(lensM.v),i1=Math.min(4,i0+1),f=lensM.v-i0,A=tabEls[i0],B=tabEls[i1];
let x=A.offsetLeft+(B.offsetLeft-A.offsetLeft)*f,w=A.offsetWidth+(B.offsetWidth-A.offsetWidth)*f,h=A.offsetHeight;const[sx,sy]=useOld?[1,1]:stretch(tab-lensM.v);
lens.style.left=(x-w*(sx-1)/2)+'px';lens.style.width=(w*sx)+'px';lens.style.top=(6+h*(1-sy)/2)+'px';lens.style.height=(h*sy)+'px';
tabEls.forEach((e,i)=>{const lit=Math.max(0,1-Math.abs(i-lensM.v));e.style.color=lit>.5?'#07090f':'#a5b0c2'});
// grade com deslize de aba
slide.t+=dt;const sp=sEase(Math.min(1,slide.t/(C.TAB_SLIDE-0.10)));
covers.forEach((e,i)=>{const c=i%cols,r=Math.floor(i/cols),lag=c*0.012,p=sEase(Math.min(1,Math.max(0,(slide.t-lag)/(C.TAB_SLIDE-0.10))));
const dx=(1-p)*slide.dir*340;e.style.left=(16+c*cw+dx)+'px';e.style.top=(16+r*chh-scrollM.v)+'px';e.style.opacity=slide.dir?p:1;
const foc=i===sel?1.09:1;e.style.transform='scale('+foc+')'});
const ring=document.getElementById('ring');ring.style.left=(16+colM.v*cw-12)+'px';ring.style.top=(16+rowM.v*chh-scrollM.v-15)+'px';ring.style.width=(118*1.09+14)+'px';ring.style.height=(177*1.09+14)+'px';
// ficha nascendo da capa
if(detail.open){detail.t+=dt;const p=sEase(Math.min(1,detail.t/C.SCREEN_IN)),d=document.getElementById('detail');d.style.transformOrigin=detail.ox+'px '+detail.oy+'px';d.style.transform='scale('+(0.9+0.1*p)+')';d.style.opacity=p}
requestAnimationFrame(frame)}
requestAnimationFrame(frame);
</script></body></html>"""

if __name__ == "__main__":
    main()
