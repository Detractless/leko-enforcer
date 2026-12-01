"""Draft construction for guided fields, with glossary answers kept in place."""

from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .context import TurnContext


class DraftBuilder:
    def build(
        self,
        normalized_text: str,
        extracted: dict,
        required: tuple[str, ...] = ("target", "duration"),
        seal_required: bool = True,
    ) -> dict:
        from voice.stt.spoken_to_written import normalize_written_text

        normalize_written_text(normalized_text)
        prefilled = {key: value for key, value in extracted.items() if value}
        missing = [key for key in required if key not in extracted]
        ask_seal = seal_required and "seal" not in extracted
        if missing:
            question: str | None = f"What {missing[0]} should I use?"
        elif ask_seal:
            question = "Should this be Sealed or Unsealed?"
        else:
            question = None
        return {
            "prefilled": prefilled,
            "missing": missing,
            "ask_seal": ask_seal,
            "question": question,
        }

    def answer_glossary_question(self, ctx: TurnContext) -> dict:
        if ctx.active_draft is None:
            answer = "There is no draft in progress yet. You can start one whenever you are ready."
        else:
            answer = "Your draft is still open and everything you have said is saved. Tell me the next detail when you are ready."
        return {"answer": answer, "draft_preserved": True}
