# Course videos

The course becomes a series of videos, in German from `docs/de/course/`
and in English from `docs/course/`: one episode per lesson and language,
all built the same way, so that they play as one continuous course. This
folder holds the recipe for both languages. The finished videos are not
kept in the repository.

## Series

The same recipe builds three series:

| | the course | the introduction | for the advanced |
|---|---|---|---|
| Episode files | `episodes/<language>/` | `episodes/intro/<language>/` with `"series": "intro"` | `episodes/advanced/<language>/` with `"series": "advanced"` |
| Lessons | `docs/course/`, `docs/de/course/` | `docs/intro/`, `docs/de/intro/` | `docs/advanced/`, `docs/de/advanced/` |
| Output name | `tamxl-kurs-NN-<slug>`, `tamxl-course-NN-<slug>` | `tamxos-einfuehrung-NN-<slug>`, `tamxos-intro-NN-<slug>` | `tamxl-fortgeschrittene-NN-<slug>`, `tamxl-advanced-NN-<slug>` |
| Length | 8 to 15 minutes | 5 to 12 minutes | 8 to 15 minutes |
| German address | "Sie", as in the written course | "du", as in the written introduction | "Sie", as in the course |

All three series are complete, like the course itself: the course has
episodes 1 to 19 in both languages (lesson 16 is split into episodes 16
and 17, lesson 17 on programs and windows is episode 18, lesson 18 on
bounds is episode 19), the introduction four, the series for the
advanced two (threads and domains). The last episode for the advanced
ends with "Fortsetzung folgt" / "To be continued" (`end`), and its
solutions are in the series' own appendix. Episodes are built again only
when their lesson changes.

A series other than the course has an entry under `series` in each
language of `languages.json`. Its keys replace those of the language
(`filePrefix`, `words`, `minutes`), and its `ui` texts replace single
texts of the language's `ui` (`course`, `end`, `tagline`, `pauseHint`).
Everything else in this README holds for both series. The introduction's
exercise slides name what the viewer should see as the result, since it
has no appendix of solutions.

## Building an episode

```
powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/course-video/build-episode.ps1 -Episode scripts/course-video/episodes/de/01-das-erste-programm.json
```

- Optional parameters:
  - `-OutDir <dir>` (default `TAMXOS_VIDEO_DIR` from `scripts/site.env`, else `build\videos`; each
    language goes into its own subfolder `de` or `en`);
  - `-Engine edge|windows` (default `edge`): the Edge neural voices
    through edge-tts, or the offline Windows voices;
  - `-Voice <name>`; without it the language's default voice speaks (see
    [Languages](#languages)):
    - with `edge` the short names `Florian`, `Conrad` and `Killian`
      (male) and `Katja`, `Seraphina` and `Amala` (female) stand for de-DE
      neural voices, `Andrew`, `Brian`, `Christopher` (en-US) and `Ryan`
      (en-GB) for English ones, and any full neural voice name works too;
      the script warns when the voice does not match the episode's
      language;
    - with `windows` any installed Windows voice works, by its name
      without "Microsoft" (`Katja`, `Stefan`, `Hedda`, …);
  - `-Rate <0.5..2.0>` (default `1.0`); with `edge` it becomes the
    percentage of `--rate` (1.1 = `+10%`);
  - `-KeepWork` keeps the intermediate files in `%TEMP%\<output name>`.
    The narration clips there are cached by engine, voice, rate and
    spoken text, so the next build only synthesises the clips that
    changed;
  - `-ValidateOnly` only checks the episode file (exit code 0 or 1).
- Output in `<OutDir>\de` or `<OutDir>\en`, named `tamxl-kurs-NN-<slug>`
  for German and `tamxl-course-NN-<slug>` for English:
  - `<name>.mp4` (1920×1080, H.264 at a fixed 1.5 Mbit/s, AAC; about
    12 MB per minute). The fixed rate matters: without it, Windows'
    software encoder made files ten times larger than its hardware
    encoder;
  - `<name>.srt`, subtitles with the original narration text;
  - `<name>.png`, the title slide as a thumbnail.

## Requirements

From Windows 11 itself:
- **Windows PowerShell 5.1** (`powershell.exe`, not `pwsh`), because it can
  call the Windows Runtime directly.
- **Microsoft Edge**, which renders the slides headless from
  `template.html` into PNG files.
- **`Windows.Media.Transcoding`**, which turns the MP3 clips of edge-tts
  into WAV files.
- **`Windows.Media.Editing.MediaComposition`**, which puts the slides and
  the narration together and encodes the MP4.

For the default narration:
- **Python 3** with **edge-tts 7.3.1**, pinned in `requirements.txt`:
  `pip install --user -r scripts/course-video/requirements.txt`. The
  script runs `python -m edge_tts` once per clip, four at a time, and
  tries a failed clip up to three more times.
- The narration text goes to Microsoft's online read-aloud service, the
  one behind Edge's "Read aloud". Nothing else leaves the machine.

Offline fallback: `-Engine windows` uses the Windows speech voices through
`Windows.Media.SpeechSynthesis`, for German `Microsoft Katja`, `Stefan`
and `Hedda`; then no text leaves the machine and nothing has to be
installed. English needs an English Windows voice (default `Zira`), which
a German Windows does not ship.

## Languages

`languages.json` holds one entry per language (`de`, `en`):

| | `de` | `en` |
|---|---|---|
| Episode files | `episodes/de/` | `episodes/en/` |
| Lessons | `docs/de/course/` | `docs/course/` |
| Output name | `tamxl-kurs-NN-<slug>` | `tamxl-course-NN-<slug>` |
| Default voice (edge) | `de-DE-FlorianMultilingualNeural` | `en-US-AndrewMultilingualNeural` |
| Default voice (windows) | `Katja` | `Zira` |
| Pronunciation | `pronounce.de.json` | `pronounce.en.json` |
| Spoken words | 1000 to 1800 | 1100 to 1900 |

- **Fixed texts** (`ui`) – every text the slides bring themselves:

  | Key | `de` | `en` |
  |---|---|---|
  | `course` | TamXL-Kurs | TamXL Course |
  | `episode` | Episode | Episode |
  | `agenda` | In dieser Episode | In this episode |
  | `exercise` | Zum Selbermachen | Try it yourself |
  | `summary` | Das Wichtigste | Key points |
  | `next` | Nächste Episode | Next episode |
  | `end` | Ende des Kurses | End of the course |
  | `output` | Ausgabe | Output |
  | `tagline` | TamXL – die Sprache von TamXOs | TamXL – the language of TamXOs |
  | `pauseHint` | Video anhalten und selbst probieren – Lösungen im Anhang des Kurses | Pause the video and try it yourself – solutions in the course appendix |

  `agenda`, `exercise` and `summary` are also the titles the schema
  check expects on those slides.
- **Speech rules** (`speechRules`) – regular expressions applied to the
  narration before the word replacements: exercise numbers such as
  "Übung 1.2" / "Exercise 1.2" become "Übung 1 Punkt 2" / "Exercise 1
  point 2" (the voices would read them as dates or decimals), and file
  names with the extensions `tmxl`, `toml`, `md`, `img`, `txt` and `json`
  become "one Punkt tmxl" / "one dot tmxl".
  - A rule with `"lowercase": true` speaks its match in small letters,
    with spaces for underscores, instead of using `replace`.
  - German uses it for constants in capitals (`RING_SIZE` becomes "ring
    size"); English turns underscores between letters into spaces.
- **Length.** Both languages run 8 to 15 minutes. Florian speaks about
  135 words per minute, pauses included; Andrew about 6 % more words in
  the same time, hence the higher word range for English.

## How an episode is built

1. **Slides.** Each slide of the episode file is rendered from
   `template.html` with the fixed texts of its language; a code slide
   with steps gives one picture per step.
2. **Narration.** Each picture gets the narration of its slide or step,
   after the speech rules and the replacements of `pronounce.<language>.json`.
   With edge-tts the text goes in through a UTF-8 file, and the MP3 that
   comes back is turned into a WAV. The silence the voice adds at the
   start and end of a clip is cut off, so the pauses below are exact.
3. **Assembly.**
   - Every picture is shown for as long as its narration lasts, plus a
     pause: 0.4 s before the narration and 0.8 s after it.
   - The title slide and the outro stay 1.5 s longer.
   - The narration clips are laid on the timeline as background audio at
     the start of their pictures.
   - The narration is synthesised before the slides are rendered, because
     the progress bar shows the end of each picture as a share of the
     whole running time.
4. **Subtitles.** The narration is cut into sentences and shown in
   blocks of at most two lines of 42 characters. Each block gets a share
   of its clip's time by length.

## The look (keep it for every episode)

- **Format and colours.** 1920×1080, with the colours of the TamXOs
  desktop:
  - background `#1B2A41`, bars `#0F1A2B`, accent orange `#FF8800`;
  - text `#E0E6EF`, secondary text `#9AA8BC`;
  - code on black `#000000` in `#E0E0E0`.
- **Bars.**
  - Top bar, 72 px: the course name (`course`) in orange on the left;
    `Episode NN · <title>` on the right.
  - Bottom edge: a 6 px orange progress bar over the whole episode, and
    `NN / total` slide numbers at the right.
- **Footer.** The footer bar is 48 px high. The progress bar runs along its
  bottom edge on a track in `#2A3A55`.
- **Fonts.** Segoe UI for text, Cascadia Mono (fallback Consolas) for
  code. Titles 64 px, points 40 px, code 34 px with line numbers. The
  titles of the title slide and the outro are 96 px, so the thumbnail can
  be read.
- **Title slide.** The episode number also appears large and faint in the
  bottom right corner.
- **Bullets.** The agenda has numbered circles, the exercises empty
  boxes, the summary check marks, and every other slide squares.
- **Code box.** Black, full width, with the border `#4A5F80` of the
  desktop window.
  - The `result` sits below it as a bar labelled with `output`, with an
    orange edge on the left.
  - Dots to the right of the title show the current step.
- **Exercise slide.** A fixed bottom line (`pauseHint`) with a pause
  symbol. The points themselves therefore do not mention the solutions.
- **Too much content.** Titles shrink to 72 %, then wrap; content shrinks
  to 56 % at most, and the script reports it.
- **Code colours.** Keywords orange, comments `#7F9F7F`, numbers
  `#8FC3FF`, strings `#E6C07B`. The lines of the current step are framed
  in orange; the other lines are dimmed to 45 %.

## Structure of every episode

The order is fixed, so the series feels like one course (the quoted
texts are the `ui` texts of the language):

1. `title` – "Episode NN" with the lesson title and the `tagline`. The
   narration greets, names the episode and says in one sentence what it
   is about.
2. `agenda` – `agenda` ("In dieser Episode", "In this episode"): 3 to 5
   points. The narration of episode 1 also says who the course is for.
   Later episodes start the agenda with one sentence that recalls the
   previous episode.
3. The lesson in its own order, as `points`, `code` and `table` slides.
   Every code example of the lesson that teaches something gets a `code`
   slide; long explanations are split over steps.
4. `exercise` – `exercise` ("Zum Selbermachen", "Try it yourself"): the
   exercises of the lesson with their expected results; the narration
   points to the solutions in the appendix and invites the viewer to
   pause the video.
5. `summary` – `summary` ("Das Wichtigste", "Key points"): 3 to 6 points.
6. `outro` – `next` and the title of the next lesson ("Nächste Episode",
   "Next episode"); the last episode shows `end` instead. The narration
   says goodbye in one or two sentences.

An episode runs 8 to 15 minutes on 15 to 30 slides, with the word range
of its language (see [Languages](#languages)). The script warns outside
these ranges.

## Episode file

UTF-8 JSON, `episodes/<language>/NN-<slug>.json`, `slug` in lower case with
hyphens and without umlauts (`ae`, `oe`, `ue`, `ss`; only file names).

```json
{
  "language": "de",
  "episode": 1,
  "slug": "das-erste-programm",
  "title": "Das erste Programm",
  "lesson": "docs/de/course/01-first-program.md",
  "next": "Ganzzahlen und Bindungen",
  "slides": [
    { "kind": "title", "say": "…" },
    { "kind": "agenda", "title": "In dieser Episode", "points": ["…"], "say": "…" },
    { "kind": "points", "title": "…", "points": ["…", "…"], "say": "…" },
    { "kind": "code", "title": "…", "lang": "tamxl", "code": "proc kmain(u: u64) -> u64 in boot\n    return 42\nend",
      "result": "result: 42",
      "steps": [ { "lines": [1], "say": "…" }, { "lines": [2, 3], "say": "…" } ] },
    { "kind": "code", "title": "…", "lang": "shell", "code": "…", "say": "…" },
    { "kind": "table", "title": "…", "header": ["…", "…"], "rows": [["…", "…"]], "say": "…" },
    { "kind": "exercise", "title": "Zum Selbermachen", "points": ["…"], "say": "…" },
    { "kind": "summary", "title": "Das Wichtigste", "points": ["…"], "say": "…" },
    { "kind": "outro", "say": "…" }
  ]
}
```

- **`language`** is `de` or `en`; without it the episode is German. The
  file lies in the folder of its language, and `lesson` points into
  `docs/de/course/` for German and `docs/course/` for English.
- **Every slide** has `kind`. It has `say` unless it has `steps`; a code
  slide may have either.
- **`points`.** At most 6 points of at most about 70 characters each.
  Inline code is written in backticks and shown in the code font; the
  same holds in table cells. Exercise points read `N.M <task> – Ergebnis:
  <value>` in German and `N.M <task> – result: <value>` in English.
- **`code`.** At most 16 lines of at most 60 characters.
  - `lang` is `tamxl` (with colours) or `shell` (shell commands and output,
    without colours).
  - `result` is optional and is shown under the code as the program's
    output.
  - `lines` in a step counts from 1; an empty list shows the whole code
    without a frame.
- **`table`.** At most 6 rows.
- **`title` and `outro`.** They take their texts from `episode`, `title`
  and `next`.

## Narration style

The same rules hold in both languages:

- **Sentences.** Short spoken sentences of at most about 20 words, and
  no nested clauses that only work on paper.
- **Speak what the slide shows; never read it out.** The slide carries
  the keywords, the narration explains them.
- **Code in speech.**
  - Name code in words: "das Schlüsselwort proc" / "the keyword proc",
    "der Typ u64" / "the type u64", "der Rückgabewert 42" / "the return
    value 42".
  - Never spell out punctuation unless it is the point ("zwei
    Bindestriche leiten einen Kommentar ein" / "two hyphens start a
    comment").
  - Write identifiers and file names as they are (`kmain`, `u64`,
    `one.tmxl`); the speech rules and the pronunciation file turn them
    into speech.
- **Plain text.** No Markdown, no backticks and no emoji in `say`;
  numbers as digits.
- **Content.** Everything follows the lesson of the episode's language.
  No new facts, no contradictions, and the results exactly as the lesson
  states them.

### German

- **Address and tone.** Addressed with "Sie" as in the written course;
  friendly, calm and precise, like a teacher.
- **Avoid "Repository" in speech.** No spelling of it sounds right; say
  "Projekt" or "Projektverzeichnis" instead ("das Projekt mit seinen
  Quellen", "vom obersten Verzeichnis des Projekts aus"). The slides may
  still show the word.

### English

- **Address and tone.** Address the viewer as "you"; friendly, calm and
  precise, like a teacher.
- **Spelling.** American spelling, as in `docs/course/`.

## Pronunciation

`pronounce.de.json` and `pronounce.en.json` map a word, matched whole and
case-sensitive, to the text the voice of that language speaks, for
example `"TamXL": "Tämm Icks El"` and `"tamxlc": "TamXL C"`. When the
voice says a word badly, add it to the file of its language and build the
episode again; the subtitles keep the written form. Both engines share
the files, and they are tuned for the neural voices: they respell code
names, keywords and literals, but not words the voice says correctly
anyway, such as `SSH` or `cargo` in German.

The speech rules of `languages.json` run before the replacements, so a
file can also respell an extension such as `tmxl`. Long code lines are
wrapped on the slides, and the narration says so once.

### Choices made so far

Pronunciation was tuned with the user: a new word that a voice may say
badly gets samples with variants for the user to choose from, and the
user corrects only the German words that bother. The choices so far:

- The names: German "Tämm Icks O-Ess", "Tämm Icks El" and "Tämm Eff Ess";
  English as the voice reads `TamXOs`, `TamXL` and `TamFS` written, so
  only the lower-case forms point to them.
- German: "Compiler" is "Kompeiler", "boot" is "Buuht", `str` is
  "String", `mmio` is "Em Em I O", `phys` is "Füs", "Closures" is
  "Klohschers", "Tokenizer" is "Tokeneiser", `src` is "Sorß"; constants
  in capitals such as `RING_SIZE` are read as "ring size" (a lowercase
  speech rule), file names as "one Punkt tmxl". `write` is "Wright",
  also inside names such as `report_write`, which need entries of their
  own because German has no underscore rule (`sys_write_file` is "sys
  Wright file"). "Tag"/"Tagged Unions" are "Täg"/"Täggd Juniens",
  `else` is "Ells", "Loader" is "Lohder", "Bootloader" is
  "Buuht-Lowder", "client(s)" is "Klaient(s)"; `secret`, `match`, `case`
  and `Cell` keep the voice's own reading.
- English: `str` is "string", `mmio` is "M M I O", `phys` is "fizz",
  `src` is "source", `wc` is "W C", `Expr` is "expression", `cli` is
  "C L I", `COM1` is "com one"; `CALC`, `TAG` and `LEN` in constants are
  lowercase words, other constants in capitals keep the voice's own
  reading.
- Chosen without samples: the words of course episodes 18 and 19
  (`sys_print`, `ui_init` and the like); for the advanced, episode 1
  (`Thread` "Thrett", `worker` "Wörker", `atomic` "ätommik", `chan_recv`
  "Tschänn rissiew") and episode 2 (`domain` and "Domain" "Domäin",
  `after` "Äfter", `bank` "Bänk", `ledger` "Ledscher", `moves_of` "Muhws
  off"); the introduction's new words (GRUB, UEFI, ext4, NVMe, sd0p1 and
  the like).
