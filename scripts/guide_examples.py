# /// script
# requires-python = ">=3.13"
# dependencies = ["cyclopts>=2.9"]
# ///
"""Read the executable examples shared by guide and publisher tests."""

import re
import shlex
from pathlib import Path

import cyclopts

GUIDE = Path(__file__).resolve().parents[1] / "docs/users-guide.md"


def examples(text: str) -> dict[str, str]:
    r"""Collect marked fences, refusing ambiguous or incomplete examples.

    Parameters
    ----------
    text : str
        Published Markdown source.

    Returns
    -------
    dict[str, str]
        Example bodies indexed by their unique marker.

    Raises
    ------
    ValueError
        A fence lacks a unique marker or closing delimiter.

    Examples
    --------
    >>> examples("<!-- tested-example: one -->\n~~~sh\nmake demo\n~~~")
    {'one': 'make demo'}
    """
    result = {}
    lines = text.splitlines()
    source = iter(enumerate(lines))
    for index, line in source:
        opening = re.match(r"^ {0,3}(`{3,}|~{3,})", line)
        if not opening:
            continue
        marker = lines[index - 1] if index else ""
        match = re.fullmatch(r"<!-- tested-example: ([a-z0-9-]+) -->", marker)
        if not match or match[1] in result:
            raise ValueError(f"Missing or duplicate example at line {index + 1}")
        delimiter = opening[1]
        close = re.compile(rf" {{0,3}}{delimiter[0]}{{{len(delimiter)},}}[ \t]*")
        end = next((i for i, closing in source if close.fullmatch(closing)), None)
        if end is None:
            raise ValueError(f"Unterminated example {match[1]}")
        result[match[1]] = "\n".join(lines[index + 1 : end])
    return result


def commands(name: str) -> list[list[str]]:
    """Parse shell arguments without executing shell syntax from Markdown.

    Parameters
    ----------
    name : str
        Marker in the repository users' guide.

    Returns
    -------
    list[list[str]]
        Argument vectors, one per logical line.

    Raises
    ------
    OSError
        The guide cannot be read.
    KeyError
        The requested marker is absent.
    ValueError
        The guide contains invalid fences or shell quoting.

    Examples
    --------
    >>> commands("demo-launch")[0]
    ['make', 'demo']
    """
    body = examples(GUIDE.read_text(encoding="utf-8"))[name]
    return [
        shlex.split(line, comments=True)
        for line in body.replace("\\\n", "").splitlines()
    ]


def publisher_arguments(version: str) -> None:
    """Emit validated publisher arguments for the Bash integration test.

    Parameters
    ----------
    version : str
        Document version expected by the Makefile.

    Raises
    ------
    ValueError
        The commands differ from the two permitted forms.

    Examples
    --------
    The integration test reads one argument per line, then invokes the
    compiled binary in a temporary directory with each group of four.

    >>> publisher_arguments("1.0")
    --write
    schemas
    --expect-version
    1.0
    --check
    schemas
    --expect-version
    1.0
    """
    prefix = [
        "cargo",
        "run",
        "-p",
        "thysalion-world",
        "--example",
        "scene-schema",
        "--",
    ]
    modes = ("--write", "--check")
    for words, mode in zip(commands("scene-schema-publisher"), modes, strict=True):
        if words != [*prefix, mode, "schemas", "--expect-version", version]:
            raise ValueError(f"Unexpected publisher arguments for {mode}")
        print(*words[len(prefix) :], sep="\n")


if __name__ == "__main__":
    cyclopts.run(publisher_arguments)
