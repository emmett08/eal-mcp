"""Run with EAL_STANZA_TEST=1 after provisioning English EWT models."""

import os
import unittest
from unittest.mock import patch

from eal_editor import nlp


class ExtractionTests(unittest.TestCase):
    def check_offsets(self, texts, backend):
        paragraphs = nlp.extract_many(texts, backend)
        self.assertEqual(len(texts), len(paragraphs))
        for text, sentences in zip(texts, paragraphs):
            end = 0
            for sentence in sentences:
                self.assertEqual(text[end:sentence["start"]].strip(), "")
                self.assertEqual(sentence["backend"], backend)
                for item in [sentence, *sentence["tokens"]]:
                    self.assertEqual(text[item["start"]:item["end"]], item["text"])
                    self.assertGreater(item["end"], item["start"])
                end = sentence["end"]
            self.assertEqual(text[end:].strip(), "")
        return paragraphs

    def test_nltk_uses_no_grammatical_labels_or_corpus_downloads(self):
        source = "  Dr Jones saw 6.002 Ω. The reading can't exclude 6.1 Ω. "
        rows, blank, repeated = self.check_offsets([source, " ", source], "nltk")
        self.assertEqual(len(rows), 2)
        self.assertEqual(blank, [])
        self.assertEqual(repeated, rows)
        for row in rows:
            self.assertEqual(row["coverage"], "tokens")
            for token in row["tokens"]:
                for key in ("lemma", "upos", "head", "deprel"):
                    self.assertIsNone(token[key])

    def test_missing_pipeline_never_changes_backend(self):
        with patch.object(nlp, "_pipeline", side_effect=RuntimeError("model missing")):
            with self.assertRaisesRegex(RuntimeError, "model missing"):
                nlp.extract("A claim.")
        with self.assertRaises(ValueError):
            nlp.extract("A claim.", "guess")

    @unittest.skipUnless(os.environ.get("EAL_STANZA_TEST") == "1", "set EAL_STANZA_TEST=1")
    def test_ewt_dependency_indices_and_spans(self):
        first = "  They can't see 6.002 Ω. They measure voltage.  "
        last = "The operator measures the voltage."
        rows, blank, parsed = self.check_offsets([first, "", last], "stanza")
        self.assertEqual(len(rows), 2)
        self.assertEqual(blank, [])
        for sentence in [*rows, *parsed]:
            self.assertEqual(sentence["coverage"], "dependencies")
            words = sentence["tokens"]
            self.assertEqual(sum(w["head"] == 0 for w in words), 1)
            for word in words:
                self.assertTrue(0 <= word["head"] <= len(words))
        words = parsed[0]["tokens"]
        verb = next(i for i, w in enumerate(words, 1) if w["lemma"] == "measure")
        dependants = {(w["text"], w["deprel"]) for w in words if w["head"] == verb}
        self.assertIn(("operator", "nsubj"), dependants)
        self.assertIn(("voltage", "obj"), dependants)
