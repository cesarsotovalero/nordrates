"""The Python code of the README runs, and gives the results in its comments."""

import re
from pathlib import Path

README = Path(__file__).parents[2] / "README.md"


def test_readme():
    code = re.search(r"```python\n(.*?)```", README.read_text(), re.S)[1]
    names = {}
    exec(code, names)
    results = re.findall(r"^(\S.*?)  # (.+)$", code, re.M)
    assert len(results) == 3
    for expression, expected in results:
        assert repr(eval(expression, names)) == expected
