[← FoolMoon](../README.md)

# Choosing a model

MoonAgent works with any chat model; one trained for tool use does best. Add as many as you like
and switch between them in Settings ▸ MoonAgent.

| Where the model runs | What you need |
| --- | --- |
| Built in | Nothing. Download a model in Settings ▸ MoonAgent and it runs on FoolMoon's own llama.cpp engine. The page suggests the models that fit your graphics card and memory. |
| [LM Studio](https://lmstudio.ai) or [Ollama](https://ollama.com) on this PC | The app and a model. FoolMoon finds it and, when MoonAgent uses it, starts its server in the background, without its window. |
| [Strata](https://github.com/Niko1221/Strata) on this PC (optional) | The app and a model started in it. See [Strata](#strata). |
| LM Studio or Ollama on another computer | Its server shared on your home network. See below. |
| An online service | An API key. There are presets for OpenAI, OpenRouter, Groq, Gemini, Anthropic, DeepSeek and Mistral, and any other OpenAI-compatible endpoint works too. OpenRouter's free models come first in the list and never fall over to a paid one. With Luna, OpenRouter is connected in one press, on its own page, with no key to copy. |
| ChatGPT, only to talk | Your own ChatGPT account and a plan that OpenAI lets other apps use. Settings ▸ MoonAgent ▸ **Continue with ChatGPT**, then choose ChatGPT in the notch. It has no tools and sees nothing of your PC but the pictures and text files you give it; it needs no Luna; the sign-in is kept encrypted on this PC. |
| Several, in your order | Settings ▸ MoonAgent ▸ Who to ask: a service, the model on this PC, Hermes Agent, OpenCode… The next one is asked when the one before does not answer. |

<p align="center">
  <img src="settings-models.webp" width="720" alt="Settings ▸ MoonAgent suggesting models for this PC's graphics card and memory">
</p>

A model on this PC answers straight away. While you are still speaking or typing, it reads the
instructions, its tools and the conversation so far, so your question is all that is left to read
when you send it. Models that can think before they answer do so briefly before a task's first
step: about half a second on a fast graphics card, and they pick the right thing to do far more
often. The steps after a tool's result, and a job on a piece of text from the launcher, never wait
for thinking. **Think before answering** in Settings ▸ MoonAgent ▸ Advanced turns it off for
FoolMoon's engine, LM Studio and Ollama, for quicker answers that are less reliable; hosted
services keep their own setting.

## Models you have in LM Studio

Settings ▸ MoonAgent lists them under **Your models in LM Studio**. Press **Use** and FoolMoon's own engine
opens the file where it lies: it is not copied, moved or deleted, and LM Studio need not be open. The engine
is about 30 MB and is downloaded once. It reads GGUF files; a model in another format, or of a kind the engine
does not know yet, is listed with the reason.

## Fast writing

A switch in Settings ▸ MoonAgent, off until you turn it on. Some models carry layers that guess the next words
(multi-token prediction), and the engine checks the guesses together. Measured with Qwen3.5 9B (Q4_K_M) wholly
on an RTX 4070 Ti SUPER:

| | Usual | Fast |
|---|---|---|
| Talking | 98 tokens/s | 116 |
| Giving a text back changed | 99 | 179 |
| Using tools | 98 | 171 |
| Reading 6,500 tokens | 1.18 s | 1.35 s |

It needs another file of the model (1.3 GB for 2B, 2.8 for 4B, 5.9 for 9B, 17.1 for 27B); the usual one stays.
It is used only when the whole model fits the graphics card. Answers may not be the same word for word.

## Strata

[Strata](https://github.com/Niko1221/Strata) is a separate open-source program (MIT) that runs models on NVIDIA and recent AMD graphics
cards, large ones too that do not fit in the card's memory. FoolMoon neither installs nor starts it, and never picks it by itself.

1. Install it: `winget install Niko1221.Strata`, or the setup on its page.
2. Open it. The first time it downloads the engine for your graphics card; then pick a model and start it.
3. In FoolMoon, open Settings ▸ MoonAgent ▸ **Add a server** and pick **Strata (this PC)**. The address is filled in
   (`http://127.0.0.1:8080/v1`); change the 8080 if you gave Strata another port.
4. Press **Test connection**, then **Save**. Strata has to stay open while MoonAgent uses it.

## A model on another computer

Useful when the desktop has the graphics card and the laptop is where you work.

1. On the computer with the model, open LM Studio, load the model and switch on
   **Serve on Local Network** in the Developer tab. For Ollama, set the environment variable
   `OLLAMA_HOST=0.0.0.0` and restart it. Let it through Windows Firewall if you are asked.
2. On the computer with FoolMoon, open Settings ▸ MoonAgent ▸ **Add a server**, pick LM Studio or
   Ollama and type the other computer's address, for example `192.168.1.20`. The usual port
   (1234 or 11434) is added for you.
3. Press **Test connection**, pick a model from the list, **Save**, then **Use**.

<p align="center">
  <img src="settings-server.webp" width="720" alt="Adding LM Studio on another computer by its address, with the connection tested">
</p>

The two computers talk over plain HTTP, so keep this to a network you trust.

## Your own API key

Under **Add a server**, pick the service, paste the key and test the connection. The key is kept
in Windows Credential Manager rather than in a settings file, and it is only ever sent to the
address it was saved with.

While an online model is in use, what you ask, what its tools read for it (files and pages
included) and the screenshots taken for computer use go to that service, under its terms.
