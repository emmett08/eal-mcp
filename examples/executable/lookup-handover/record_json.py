"""Read records with the native reader's rule for duplicate decoded keys."""

import json


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key {key!r}")
        result[key] = value
    return result


def loads(text):
    return json.loads(text, object_pairs_hook=unique_object)
