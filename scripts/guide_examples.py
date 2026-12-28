"""Read the executable examples shared by guide and publisher tests."""

import re
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

GUIDE = Path(__file__).resolve().parents[1] / "docs/users-guide.md"


def examples(text: str) -> dict[str, str]:
    """Collect marked fences, refusing ambiguous or incomplete examples."""
    result = {}
    lines = text.splitlines()
    source = iter(enumerate(lines))
    for index, line in source:
        if not line.startswith("```"):
            continue
        marker = lines[index - 1] if index else ""
        match = re.fullmatch(r"<!-- tested-example: ([a-z0-9-]+) -->", marker)
        if not match or match[1] in result:
            raise ValueError(f"Missing or duplicate example at line {index + 1}")
        for end, closing in source:
            if closing == "```":
                result[match[1]] = "\n".join(lines[index + 1:end])
                break
        else:
            raise ValueError(f"Unterminated example {match[1]}")
    return result


def commands(name: str) -> list[list[str]]:
    """Parse shell arguments without executing shell syntax from Markdown."""
    body = examples(GUIDE.read_text(encoding="utf-8"))[name]
    return [shlex.split(line, comments=True) for line in body.replace("\\\n", "").splitlines()]


def exercise_publisher(binary: Path, version: str) -> None:
    """Run only the two documented publisher modes in a disposable workspace."""
    prefix = "cargo run -p thysalion-world --example scene-schema --".split()
    with tempfile.TemporaryDirectory() as work:
        (Path(work) / "schemas").mkdir()
        for words, mode in zip(commands("scene-schema-publisher"), ("--write", "--check"), strict=True):
            if words != [*prefix, mode, "schemas", "--expect-version", version]:
                raise ValueError(f"Unexpected publisher arguments for {mode}")
            subprocess.run([binary, *words[len(prefix):]], cwd=work, check=True, timeout=30)


if __name__ == "__main__":
    exercise_publisher(Path(sys.argv[1]).resolve(), sys.argv[2])
