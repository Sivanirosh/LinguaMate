# ZenkAI design

## Vision

ZenkAI is a browser-based reading app for people reading books in a foreign language. It provides contextual help without requiring the reader to leave the page, consult a dictionary, or compose a question.

The reading surface is the interface. Help temporarily augments the text without competing with it. The primary measure of success is whether the reader understands a difficult passage and continues without losing their place.

This document records the agreed experience direction and implementation constraints. Interaction details require prototype validation. Technical architecture remains undecided.

## Implementation language

Application code is written in Rust. This is a project constraint, not a framework selection.

The application remains browser-based. Rust does not require a custom text layout engine or replace the book's HTML and CSS. Rendering must satisfy the fidelity and accessibility requirements below.

## Book format and rendering fidelity

Reflowable EPUB is the only supported book format and a hard prerequisite. PDF, fixed-layout EPUB, standalone HTML, plain text, and Markdown are outside scope.

The reader renders the publication as a book, preserving its reading order, chapter structure, headings, paragraphs, emphasis, images, links, and book-specific styling. Extracting text into a generic reading template does not satisfy this requirement.

Faithful rendering preserves the publication's structure and presentation while allowing text to reflow for the viewport and the reader's typography and accessibility settings. It does not require fixed page boundaries or pixel-identical rendering across devices.

Contextual help must work with the rendered book without flattening its structure or changing its layout. Imported content remains untrusted; preserving presentation does not authorize execution of book-provided scripts.

## Reading surface

The book is the default screen. Opening the app resumes the current book at the saved reading position.

Typography and reading controls support comfortable, sustained reading. No chat panel, vocabulary dashboard, learning score, or predicted unfamiliar-word highlights appear by default.

The original text remains unchanged. Showing or dismissing help must not change line wrapping, move the reading position, or obscure the passage being explained.

## Ephemeral contextual help

The primary pointer interaction is hover with a brief dwell:

1. The reader rests the pointer over an unfamiliar word.
2. A brief dwell distinguishes deliberate interest from passing pointer movement.
3. A short contextual meaning appears beside the text.
4. Moving away dismisses the help and leaves the page unchanged.

Help remains visible while the pointer is over either the source span or its explanation. Moving between them must not dismiss it prematurely. It does not disappear on a timer while the reader is using it.

Touch and keyboard users receive equivalent temporary help through an explicit gesture or action. The exact interactions remain to be tested. Hover must not be the only way to access help.

## Context determines meaning

The selected word is the entry point, not necessarily the unit of understanding. The explanation uses the surrounding passage to identify the relevant meaning.

When a word belongs to an idiom or other expression, help explains that expression rather than supplying a misleading literal definition. A subtle, temporary underline identifies the source span being explained.

The explanation provides the meaning in this passage, in the reader's preferred language. It does not list unrelated dictionary definitions or begin with grammatical terminology. If the passage is genuinely ambiguous, the explanation states that briefly rather than presenting an uncertain interpretation as fact.

## Presentation

- Keep the explanation short enough to understand at a glance.
- Place it close to the source without covering the passage.
- Show only one explanation at a time.
- Do not add buttons, follow-up suggestions, or a conversation field.
- Do not leave persistent highlights or a visible history after dismissal.
- Do not animate the appearance of this frequently repeated interaction.
- Preserve readable contrast, keyboard access, and screen-reader access.

The help is ephemeral. There is no deeper discussion or follow-up workflow in this initial experience.

## Responsiveness

The dwell delay prevents accidental activation. It is distinct from the time required to produce an explanation. Generating help should not add a noticeable wait after intentional activation.

Moving between nearby words must not cause flicker or display outdated answers. A response for an earlier word must never replace help for the current word. A response arriving after dismissal must not reopen the explanation.

Reading remains available while help loads or fails. Assistance must not block navigation or move the page.

## Initial scope

The initial experience consists of reading a book and requesting temporary contextual understanding directly from its text.

Chat, follow-up questions, quizzes, flashcards, streaks, proactive tutoring, voice invocation, and learning dashboards are outside this scope.

## Prototype validation

The next design work focuses on activation, contextual scope, placement, and dismissal. Dwell timing, phrase identification, and touch and keyboard interactions are not yet fixed.

Validation should cover unfamiliar words, idioms, ambiguous passages, rapid pointer movement, movement into the explanation, and delayed or failed responses. It should also cover narrow screens and non-pointer access.

The experience succeeds when a brief glance resolves the uncertainty and reading continues. More interactions or longer engagement with help are not goals.
