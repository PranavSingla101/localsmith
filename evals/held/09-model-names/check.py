import held

HIDDEN = r"""
use names::*;
fn is(raw: &str, name: &str, build: &str) { assert_eq!(shown(raw), (name.to_string(), build.to_string()), "{raw}"); }
#[test]
fn lsm_names() {
    is("Qwen4-35B-A3B-UD-Q2_K_XL", "Qwen 4 35B", "UD-Q2_K_XL");
    is("gemma4:12b", "Gemma 4 12B", "");
    is("qwen3.6:35b-a3b-q4_K_M", "Qwen 3.6 35B", "Q4_K_M");
    is("Muse-Glimmer-1.5-30B-it-iq2_xxs", "Muse Glimmer 1.5 30B", "IQ2_XXS");
    is("gemma-4-26b-GSQ", "Gemma 4 26B", "GSQ");
    is("deepseek-r1:latest", "Deepseek R1", "");
    is("GPT-20b-bf16", "GPT 20B", "BF16");
    is("Mini 3 Instruct.GGUF", "Mini 3 Instruct.GGUF", "");
    is("llama3-8B-INSTRUCT-gguf", "Llama 3 8B", "");
}
#[test]
fn lsm_edges() {
    is("", "", "");
    is("--:", "", "");
    is("Q4-x", "Q4 X", "");
    is("éclair-7b", "Éclair 7B", "");
    is("日本-2b", "日本 2B", "");
    is("a-é-ab", "A É Ab", "");
    is("b-1bb-.b", "B 1bb .B", "");
}
"""


def check(t):
    held.rust(t, HIDDEN)


WRONG = [
    ('ref+first part can be a build', {'src/lib.rs': lambda s: s.replace('i > 0 && is_shrink(t)', 'is_shrink(t) && i < 99')}, None),
    ('ref+keeps active sizes', {'src/lib.rs': lambda s: s.replace("lower.starts_with('a') &&", 'false &&')}, None),
    ('ref+two letters are enough', {'src/lib.rs': lambda s: s.replace('letters >= 3', 'letters >= 1')}, None),
    ('ref+no capitals rule', {'src/lib.rs': lambda s: s.replace(' || capitals', ' || capitals && t.len() > 9')}, None),
]
