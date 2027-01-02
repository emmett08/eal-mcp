"""Replay and mutation checks for the source-bound editorial protocol."""
import json
import sys
import unittest
from unittest.mock import patch

from eal_editor.repair import affected, apply, digest, invoke, iterate, prompt, request, validate


def diagnose(text):
    triggers = {'either installation': 'RE065', 'measured resistance': 'RE063'}
    return [code for phrase, code in triggers.items() for _ in range(text.count(phrase))]


class RepairTest(unittest.TestCase):
    def setUp(self):
        self.target = (r'If either installation can produce the sequence $3.5,3.5,\ldots$ '
                       'indefinitely, both replacements remain possible after any finite '
                       'number of these readings.')
        self.source = 'The buyer might request another reading. ' + self.target + ' Waiting takes time.'
        self.req = request('evidence.Q7', self.source, self.target, 'RE065', 'conditional',
                           protected=['installation'])
        self.proposal = {
            'request_sha256': digest(self.req), 'proposer': 'writer', 'mode': 'teach',
            'note_key': 'RE065_Overlap',
            'diagnosis': ('One installation alone could produce the sequence. The buyer '
                          'must establish that both can produce it.'),
            'correction': (r'If each installation can produce the sequence $3.5,3.5,\ldots$ '
                           'indefinitely, any finite prefix remains compatible with both.'),
            'status': 'conditional', 'reason': 'The conclusion depends on both possibilities.',
        }
        self.review = {'proposal_sha256': digest(self.proposal), 'reviewer': 'editor',
                       'approved': True, 'reason': 'Each hypothesis permits the same sequence.'}

    def revise(self, **changes):
        candidate = dict(self.proposal, **changes)
        review = dict(self.review, proposal_sha256=digest(candidate))
        return apply(self.req, candidate, review, diagnose)

    def test_adjacent_footnote_and_assertion(self):
        text = self.revise()
        self.assertIn(f'“{self.target}”[^RE065_Overlap] ' + self.proposal['correction'], text)
        self.assertTrue(text.endswith('[^RE065_Overlap]: ' + self.proposal['diagnosis']))
        self.assertIn('Waiting takes time.', text)
        self.assertEqual(self.req['source'], self.source)

    def test_compositor_keeps_the_pair(self):
        def compose(target, proposal):
            return '“' + target + '”\\nt{' + proposal['note_key'] + '} ' + proposal['correction']
        revised = apply(self.req, self.proposal, self.review, diagnose, render=compose)
        self.assertIn(r'”\nt{RE065_Overlap} If each installation', revised)
        for transform in (lambda s: s.replace('RE065_Overlap', 'RE065_Else'),
                          lambda s: s.replace('“', '').replace('”', ''),
                          lambda s: s.replace('”', '” An aside.'),
                          lambda s: s.replace('} If', '} Another topic. If'),
                          lambda s: s.replace('either', 'neither'),
                          lambda s: s.replace('each', 'one')):
            with self.assertRaises(ValueError):
                apply(self.req, self.proposal, self.review, diagnose,
                      render=lambda target, p: transform(compose(target, p)))

    def test_replacement_removes_example(self):
        self.assertEqual(self.revise(mode='replace', diagnosis='', note_key=''),
                         self.source.replace(self.target, self.proposal['correction']))
        with self.assertRaises(ValueError):
            self.revise(mode='replace')

    def test_stale_or_ambiguous_source(self):
        with self.assertRaises(ValueError):
            request('x', self.source + self.target, self.target, 'RE065', 'conditional')
        with self.assertRaises(ValueError):
            validate(dict(self.req, source=self.source + ' A revision.'), self.proposal)
        with self.assertRaises(ValueError):
            validate(dict(self.req, site='y'), self.proposal)
        with self.assertRaises(ValueError):
            request('x', self.source, self.target, 'RE065', 'conditional', protected=['not here'])

    def test_independent_review(self):
        for changes in ({'reviewer': 'WRITER'}, {'approved': False}, {'approved': 'True'},
                        {'approved': 1}, {'reason': ''}, {'proposal_sha256': 'stale'}):
            with self.assertRaises(ValueError):
                apply(self.req, self.proposal, dict(self.review, **changes), diagnose)
        with self.assertRaises(ValueError):
            apply(self.req, dict(self.proposal, reason='The proposal changed after the review.'),
                  self.review, diagnose)

    def test_new_defects_or_markers_cannot_hide_in_prose(self):
        for changes in ({'status': 'observed'}, {'correction': self.target},
                        {'diagnosis': 'The measured resistance changed during the experiment.'},
                        {'diagnosis': r'The formula included a nested \footnote{problem}.'},
                        {'correction': self.proposal['correction'] + ' The measured resistance varies.'},
                        {'note_key': 'RE063_Overlap'}, {'mode': 'publish'}, {'approved': True}):
            with self.assertRaises(ValueError):
                self.revise(**changes)

    def test_cross_sentence_regression(self):
        def contextual(text):
            return diagnose(text) + ['R4'] * text.count('reading. If each')
        with self.assertRaisesRegex(ValueError, 'paragraph'):
            apply(self.req, self.proposal, self.review, contextual)

    def test_math_and_protected_terms(self):
        for old, new in [('3.5', '3.6'), ('installation', 'circuit'), (r'\ldots', '...')]:
            with self.assertRaises(ValueError):
                self.revise(correction=self.proposal['correction'].replace(old, new))
        for term in (r'\(x > 4\)', r'\[z \in X\]', '6 Ω', '3 A', '6\u202fΩ', r'$$E=mc^2$$', 'a ≤ b'):
            original = f'The chapter requires {term}.'
            req = request('y', original, original, 'RE062', 'conditional')
            candidate = dict(self.proposal, request_sha256=digest(req), note_key='RE062_Y',
                             correction='The operator applied the agreed contract.')
            with self.assertRaisesRegex(ValueError, 'protected'):
                validate(req, candidate)

    def test_offline_prompt_never_calls_a_model(self):
        with patch('subprocess.run') as run:
            payload = prompt(self.req)
            self.assertEqual(payload['request_sha256'], self.proposal['request_sha256'])
            validate(payload['request'], self.proposal)
            run.assert_not_called()

    def test_subprocess_only_proposes(self):
        program = ('import json,sys; payload=json.load(sys.stdin); '
                   'p=json.loads(sys.argv[1]); assert p["request_sha256"]==payload["request_sha256"]; '
                   'print(json.dumps(p))')
        argv = [sys.executable, '-c', program, json.dumps(self.proposal)]
        self.assertEqual(invoke(argv, self.req), self.proposal)
        with self.assertRaises(ValueError):
            invoke(argv[:-1] + [json.dumps(dict(self.proposal, approved=True))], self.req)
        for argv in ('echo bad', [], [sys.executable, '-c', 'raise SystemExit(3)'],
                     [sys.executable, '-c', 'print("unstructured model output")'],
                     [sys.executable, '-c', """print('{"x":1,"x":2}')"""]):
            with self.assertRaises(ValueError):
                invoke(argv, self.req)
        with self.assertRaisesRegex(ValueError, 'timed out'):
            invoke([sys.executable, '-c', 'import time; time.sleep(5)'], self.req, timeout=0.05)

    def test_dependencies_and_adjacent_context(self):
        consumers = {'a': ['d'], 'd': ['e'], 'e': ['d'], 'b': ['f']}
        self.assertEqual(affected(['b'], consumers, ['a', 'b', 'c', 'unrelated']),
                         {'a', 'b', 'c', 'd', 'e', 'f'})

    def test_convergence_and_nonconvergence(self):
        initial = {'draft': [1, 2]}
        def advance(state):
            if state['draft']:
                state['draft'].pop()
                return state
        self.assertEqual(iterate(initial, advance), ({'draft': []}, 'clean', 2))
        self.assertEqual(initial, {'draft': [1, 2]})
        self.assertEqual(iterate(1, lambda n: n), (1, 'stalled', 0))
        self.assertEqual(iterate(0, lambda n: 1 - n), (1, 'cycle', 1))
        self.assertEqual(iterate(0, lambda n: n + 1, budget=2), (2, 'budget', 2))


if __name__ == '__main__':
    unittest.main()
