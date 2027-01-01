import json, sys
try:
    with open("base_score.json") as f:
        d = json.load(f)
    assert d["metric"] == "humaneval_mbpp"
    assert d["model"] == "Qwen/Qwen3-Coder-30B-A3B-Instruct"
    assert d["hardware"] == "iron"
    assert d["date"]
    assert 0.0 <= float(d["score"]) <= 100.0
    assert d.get("version")
    assert d.get("num_examples")
except Exception as e:
    print("Preflight blocked: base_score.json missing/invalid (" + str(e) + "). Measure BASE_SCORE on target hardware first.")
    sys.exit(1)
BASE_SCORE = float(d["score"])
from llmcompressor.entrypoints import oneshot
oneshot(model="Qwen/Qwen3-Coder-30B-A3B-Instruct", recipe="W4A16_AWQ", num_calibration_samples=512, moe_calibrate_all_experts=True, ignore=["lm_head", "re:.*mlp.gate$"])
model.save_pretrained("./models/qwen3-coder-4bit/", save_compressed=True)
tokenizer.save_pretrained("./models/qwen3-coder-4bit/")
oneshot(model="Qwen/Qwen3-Coder-30B-A3B-Instruct", recipe="W8A8_SmoothQuant", num_calibration_samples=512, moe_calibrate_all_experts=True, ignore=["lm_head", "re:.*mlp.gate$"])
model.save_pretrained("./models/qwen3-coder-8bit/", save_compressed=True)
tokenizer.save_pretrained("./models/qwen3-coder-8bit/")