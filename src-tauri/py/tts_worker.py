"""Speech worker for FoolMoon's neural voices.

FoolMoon starts this script with the Python environment it set up in Settings > Speech and keeps
it running, so the model is loaded once. Requests come in on stdin, one JSON object per line;
every request gets exactly one JSON line back on stdout, carrying the request's "id". Anything the
libraries print goes to stderr so it never mixes with the replies.

    python tts_worker.py kokoro <models dir>
    python tts_worker.py chatterbox|moss|pocket <models dir> [--prefetch]
"""

import json
import os
import sys
import time
import wave

# FoolMoon brings the Visual C++ runtime along on PCs that lack it; native modules look there too.
if os.environ.get("FOOLMOON_VCRT") and hasattr(os, "add_dll_directory"):
    try:
        os.add_dll_directory(os.environ["FOOLMOON_VCRT"])
    except OSError:
        pass

OUT = sys.stdout
sys.stdout = sys.stderr


def reply(**fields):
    OUT.write(json.dumps(fields, ensure_ascii=False) + "\n")
    OUT.flush()


def save_wav(path, samples, rate):
    import numpy as np

    pcm = (np.clip(np.asarray(samples, dtype=np.float32).reshape(-1), -1.0, 1.0) * 32767).astype("<i2")
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(int(rate))
        w.writeframes(pcm.tobytes())
    return len(pcm) * 1000 // int(rate)


def read_clip(path, rate, channels):
    """A voice clip as float32 (1, channels, samples) at `rate`, read with soundfile."""
    import numpy as np
    import soundfile as sf

    audio, sr = sf.read(path, dtype="float32", always_2d=True)
    if sr != rate and len(audio):
        n = int(round(len(audio) * rate / sr))
        at = np.linspace(0, len(audio) - 1, n)
        audio = np.stack([np.interp(at, np.arange(len(audio)), audio[:, c]) for c in range(audio.shape[1])], axis=1)
    if audio.shape[1] != channels:
        mono = audio.mean(axis=1, keepdims=True)
        audio = np.repeat(mono, channels, axis=1)
    return np.ascontiguousarray(audio.T[None, :, :], dtype=np.float32)


class KokoroEngine:
    # The first letter of a Kokoro voice says its language.
    LANGS = {"a": "en-us", "b": "en-gb", "e": "es", "f": "fr-fr", "h": "hi", "i": "it", "j": "ja", "p": "pt-br", "z": "cmn"}

    def __init__(self, models):
        from kokoro_onnx import Kokoro

        self.tts = Kokoro(os.path.join(models, "kokoro-v1.0.int8.onnx"), os.path.join(models, "voices-v1.0.bin"))

    def load(self, lang):
        pass

    def voices(self):
        v = self.tts.voices
        return sorted(v.files if hasattr(v, "files") else v.keys())

    def say(self, text, voice, lang, speed, out):
        voice = voice or "af_heart"
        names = self.voices()
        if voice not in names:
            voice = names[0]
        # Kokoro has no Turkish voice; espeak's Turkish phonemes still read Turkish text far
        # better than an English voice guessing at it.
        code = "tr" if lang == "tr" else self.LANGS.get(voice[0], "en-us")
        samples, rate = self.tts.create(text, voice=voice, speed=max(0.5, min(2.0, speed)), lang=code)
        return save_wav(out, samples, rate)


class ChatterboxEngine:
    def __init__(self, models):
        import torch

        self.torch = torch
        # FoolMoon asks for the processor when the graphics card has no room left next to the
        # model MoonAgent uses: sharing a full card slows both down many times over.
        want = os.environ.get("FOOLMOON_TTS_DEVICE", "")
        self.device = "cpu" if want == "cpu" or not torch.cuda.is_available() else "cuda"
        self.models = {}
        self.defaults = {}
        self.conds = {}

    def model(self, kind):
        if kind not in self.models:
            # One model on the graphics card at a time: the other language's would otherwise stay
            # there too, holding gigabytes a model next to it needs.
            if self.device == "cuda" and self.models:
                self.models.clear()
                self.defaults.clear()
                self.conds.clear()
                self.free()
            if kind == "turbo":
                from chatterbox.tts_turbo import ChatterboxTurboTTS

                # Nano is the CPU-friendly build of Turbo.
                m = ChatterboxTurboTTS.from_pretrained(device=self.device, nano=self.device == "cpu")
            else:
                from chatterbox.mtl_tts import ChatterboxMultilingualTTS

                m = ChatterboxMultilingualTTS.from_pretrained(device=self.device, t3_model="v3")
            self.models[kind] = m
            self.defaults[kind] = m.conds
        return self.models[kind]

    def load(self, lang):
        self.model("turbo" if lang == "en" else "mtl")

    def voices(self):
        return []

    def say(self, text, voice, lang, speed, out):
        kind = "turbo" if lang == "en" else "mtl"
        m = self.model(kind)
        # Preparing a cloned voice is the slow part, so do it once per clip and model.
        if voice and os.path.isfile(voice):
            key = (kind, voice, os.path.getmtime(voice))
            if key not in self.conds:
                m.prepare_conditionals(voice)
                self.conds[key] = m.conds
            m.conds = self.conds[key]
        else:
            m.conds = self.defaults[kind]
        with self.torch.inference_mode():
            if kind == "turbo":
                wav = m.generate(text)
            else:
                wav = m.generate(text, language_id=lang if lang else "en")
        ms = save_wav(out, wav.squeeze().detach().cpu().numpy(), m.sr)
        # what the sentence needed while it was made goes back to the card for others
        del wav
        self.free()
        return ms

    def free(self):
        import gc

        gc.collect()
        if self.device == "cuda":
            self.torch.cuda.empty_cache()

    def prefetch(self):
        self.model("turbo")
        self.model("mtl")


class MossEngine:
    """MOSS-TTS-Nano on ONNX Runtime, on the CPU. Its runtime code sits in "src" next to the
    models folder. That code imports torch only to read a voice clip; soundfile does that here, so
    the environment needs no torch at all."""

    # The built-in voices FoolMoon offers: the reading voices, not the ones made from a celebrity
    # or from anime characters.
    VOICES = ["Ava", "Bella", "Adam", "Nathan", "Junhao", "Zhiming", "Weiguo", "Yuewen", "Lingyu"]

    def __init__(self, models):
        import types

        sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(models)), "src"))
        for name in ("torch", "torchaudio"):
            sys.modules.setdefault(name, types.ModuleType(name))
        self.models = models
        self.rt = None

    def runtime(self):
        if self.rt is None:
            from onnx_tts_runtime import OnnxTtsRuntime

            prompts = {}

            class Runtime(OnnxTtsRuntime):
                def _load_reference_audio(rt, path):
                    codec = rt.codec_meta["codec_config"]
                    return read_clip(str(path), int(codec["sample_rate"]), int(codec["channels"]))

                # Encoding a clip takes a moment, so do it once per clip.
                def resolve_prompt_audio_codes(rt, *, voice, prompt_audio_path):
                    if not prompt_audio_path:
                        return super().resolve_prompt_audio_codes(voice=voice, prompt_audio_path=None)
                    key = (prompt_audio_path, os.path.getmtime(prompt_audio_path))
                    if key not in prompts:
                        prompts[key] = super().resolve_prompt_audio_codes(voice=None, prompt_audio_path=prompt_audio_path)
                    return prompts[key]

            threads = max(2, min(8, (os.cpu_count() or 4) // 2))
            self.rt = Runtime(model_dir=self.models, thread_count=threads, output_dir=os.path.join(self.models, "out"))
        return self.rt

    def load(self, lang):
        self.runtime()

    def voices(self):
        return list(self.VOICES)

    def say(self, text, voice, lang, speed, out):
        import numpy as np

        rt = self.runtime()
        clip = voice if voice and os.path.isfile(voice) else None
        name = voice if voice in self.VOICES else self.VOICES[0]
        r = rt.synthesize(text=text, voice=name, prompt_audio_path=clip, output_audio_path=out, enable_wetext=False)
        return save_wav(out, np.asarray(r["waveform"], dtype=np.float32).mean(axis=1), r["sample_rate"])

    def prefetch(self):
        self.runtime().warmup()


class PocketEngine:
    """Kyutai's Pocket TTS: one small model per language, made for the CPU."""

    LANGS = {"en": "english", "fr": "french", "de": "german", "pt": "portuguese", "it": "italian", "es": "spanish", "nl": "dutch"}
    # The voice each language's model is shown with.
    HOME = {"fr": "estelle", "de": "juergen", "pt": "rafael", "it": "giovanni", "es": "lola", "nl": "daan"}

    def __init__(self, models):
        self.models = {}
        self.states = {}

    def model(self, lang):
        lang = lang if lang in self.LANGS else "en"
        if lang not in self.models:
            from pocket_tts import TTSModel

            self.models[lang] = TTSModel.load_model(language=self.LANGS[lang])
        return lang, self.models[lang]

    def load(self, lang):
        self.model(lang)

    def voices(self):
        from pocket_tts.utils.utils import _ORIGINS_OF_PREDEFINED_VOICES

        return sorted(_ORIGINS_OF_PREDEFINED_VOICES)

    def say(self, text, voice, lang, speed, out):
        lang, m = self.model(lang)
        # A clip is only cloned when the weights that allow it could be fetched.
        if voice and os.path.isfile(voice) and m.has_voice_cloning:
            key = (lang, voice, os.path.getmtime(voice))
        else:
            voice = voice if voice in self.voices() else self.HOME.get(lang, "alba")
            key = (lang, voice)
        if key not in self.states:
            self.states[key] = m.get_state_for_audio_prompt(voice)
        audio = m.generate_audio(self.states[key], text)
        return save_wav(out, audio.detach().cpu().numpy(), m.sample_rate)

    def prefetch(self):
        _, m = self.model("en")
        self.states[("en", "alba")] = m.get_state_for_audio_prompt("alba")


ENGINES = {"kokoro": KokoroEngine, "chatterbox": ChatterboxEngine, "moss": MossEngine, "pocket": PocketEngine}


def main():
    if len(sys.argv) < 3 or sys.argv[1] not in ENGINES:
        reply(error="usage: tts_worker.py " + "|".join(ENGINES) + " <models dir>")
        return
    name, models = sys.argv[1], sys.argv[2]
    try:
        engine = ENGINES[name](models)
        if "--prefetch" in sys.argv:
            engine.prefetch()
            reply(ok=True)
            return
    except Exception as e:  # report so FoolMoon gets a readable error
        reply(error=f"{type(e).__name__}: {e}")
        # an install that cannot load the model has failed, whatever was downloaded
        sys.exit(1)
    reply(ready=True, device=getattr(engine, "device", "cpu"))
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        rid = None
        try:
            req = json.loads(line)
            rid = req.get("id")
            if req.get("op") == "voices":
                reply(id=rid, voices=engine.voices())
                continue
            t = time.time()
            if req.get("op") == "load":
                engine.load(req.get("lang", "en"))
                reply(id=rid, ok=True, took=int((time.time() - t) * 1000))
                continue
            ms = engine.say(req["text"], req.get("voice", ""), req.get("lang", "en"), float(req.get("speed", 1.0)), req["out"])
            reply(id=rid, ok=True, out=req["out"], ms=ms, took=int((time.time() - t) * 1000))
        except Exception as e:
            reply(id=rid, error=f"{type(e).__name__}: {e}")


if __name__ == "__main__":
    main()
