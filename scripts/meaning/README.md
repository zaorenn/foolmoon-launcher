# How crates/moonmean's model is made

`moon-meaning.bin` is [paraphrase-multilingual-MiniLM-L12-v2](https://huggingface.co/sentence-transformers/paraphrase-multilingual-MiniLM-L12-v2)
(Apache-2.0), trained further to pick one of 39 actions and to mark the words it is about, with its vocabulary cut to the 18,000 pieces
Turkish and English use most and its numbers kept in a byte each.

It learned from sentences written here (`gen.mjs`, `more.txt`, `bank.txt`, `bank2.txt`), from 8,704 sentences of invented people (`said.tsv`) and from Amazon's
[MASSIVE](https://github.com/alexa/massive) 1.1 (CC BY 4.0). `model/exam.txt` was never trained on. Its first part was looked at while the training sentences were being improved; its second part was not,
until the model was finished.

People do not talk the way a list of commands does. `people.mjs` lets a model on this PC (Gemma 4 E4B, Apache-2.0) speak as many different
people; `judge.mjs` has another one (Qwen3.5 9B, Apache-2.0) say what each sentence asks for, without knowing what it was written for, and
only those both agree on were kept. `hard.tsv` holds public sentences an earlier model took for commands (`hard.mjs`).

`crates/moonmean/model/people.txt` is the test for this: 775 sentences by a third model (`kinds.mjs`), never trained on. Half of them were
looked at while the model was made; the other 390 were not, and counted once at the end:

| | done right | done wrong | left to the chosen model |
|---|---|---|---|
| before the invented people | 152 | 40 | 198 |
| after | 246 | 19 | 125 |

To make it again, in this folder, with Python, PyTorch, transformers and an NVIDIA GPU:

1. Unpack MASSIVE 1.1 here, so that `1.1/data/tr-TR.jsonl` exists, and put word counts (`word count` on each line) of Turkish and English in
   `freq/tr.txt` and `freq/en.txt`; they only decide which words stay in the vocabulary.
2. For new sentences, with two models served on this PC: `node people.mjs <port> raw.tsv <seconds>`, `node judge.mjs <port> raw.tsv said.tsv`.
   Then `node gen.mjs`, `node prep.mjs`, `node exam.mjs`
3. `python train.py 12 24 3 2`, then `python pack.py <what it saved> ../../crates/moonmean/model/moon-meaning.bin`
4. `cargo test` in `crates/moonmean` sits the exam and the people's test, which spoils the sentences in another way every time.
